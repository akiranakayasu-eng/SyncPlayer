import Foundation
import Darwin

/// Master: owns the schedule, answers clock pings, announces the schedule.
/// Any Mac can become master. If it hears a newer master, it steps down (onDemote).
final class Master {
    let transport: Transport
    let id = UUID().uuidString
    /// Priority: the newest master wins. Given by the caller as larger than any master this
    /// Mac has heard of, so a Mac whose wall clock is behind can still take over.
    let since: Double
    private let sock: UDPSocket          // clock answers + beacon sending
    private let listen: UDPSocket        // hears other masters' beacons
    private var targets: [sockaddr_in]
    private var ifaceTargets: [sockaddr_in] = []   // only touched on sendQueue
    private var ifaceAt = -100.0
    private let useInterfaces: Bool      // false when --broadcast names where to send

    private let extraHosts: [String]

    static let anyBroadcast = "255.255.255.255"

    /// Where the beacon goes. The interfaces' own broadcast addresses are added only while the
    /// broadcast address is the default: `--broadcast` says where to send, so that a test master can
    /// be kept off every other network (`--broadcast 127.0.0.1 --to <host>`).
    static func beaconHosts(broadcast: String, extra: [String], interfaces: [String]) -> [String] {
        var out = [broadcast, "127.0.0.1"] + extra      // 127.0.0.1: followers on this Mac
        if broadcast == anyBroadcast { out += interfaces.filter { !out.contains($0) } }
        return out
    }
    private(set) var schedule: Schedule
    private var timer: Timer?
    var onDemote: (() -> Void)?
    /// Movie names, announced so followers can warn when theirs differ.
    var fileLabel: () -> String = { "" }
    /// Loop policy from the show: together (common loop) and a fixed length (0 = automatic).
    var loopPolicy: () -> (together: Bool, fixed: Double) = { (true, 0) }
    /// Each follower's longest clip and when it was last heard (guarded by lock). A Mac silent
    /// for `forgetAfter` drops out, so the automatic length can shrink again (clip replaced,
    /// Mac removed). Long enough that a Mac restarting or a short network drop does not change
    /// the loop for everyone. The previous master's loop is kept that long too.
    private var reported: [String: (dur: Double, at: Double)] = [:]
    private let forgetAfter = 300.0
    private var inherited: (dur: Double, until: Double)?
    private let lock = NSLock()
    /// Show sharing: the TCP service (nil when the port is taken) and what the beacon says about it.
    private var showServer: ShowServer?
    private var sharedRef: ShowRef?
    /// Ask every Mac to show its name and screen numbers (read when announcing).
    var ident: () -> Bool = { false }
    /// This Mac's name and app version, sent in the beacon.
    var name = ""
    var ver = ""
    /// What each follower last told in its pings (by address and port), for the list of all Macs.
    struct Peer: Equatable { var name: String; var ver: String; var err: Double?; var warn: String?; var file: String?; var seat: String? = nil
        /// "mac", "win", "ios", "linux"; nil from a follower that does not say (a Mac before the Seat Map).
        var os: String? = nil
        var at: Double }
    private var peerTable: [String: Peer] = [:]   // guarded by lock
    /// Followers heard in the last 3 s, by name.
    var peers: [Peer] {
        let now = hostNow()
        lock.lock(); defer { lock.unlock() }
        peerTable = peerTable.filter { now - $0.value.at < 3 }
        return peerTable.values.sorted { $0.name < $1.name }
    }

    /// initial: the schedule to continue (already in this Mac's clock), so taking over is seamless.
    init(transport: Transport, broadcast: String, extraTargets: [String], initial: Schedule?, since: Double,
         fileLabel: @escaping () -> String, loopPolicy: @escaping () -> (together: Bool, fixed: Double)) throws {
        self.transport = transport
        self.since = since
        self.fileLabel = fileLabel
        self.loopPolicy = loopPolicy
        sock = try UDPSocket(port: Ports.clock, broadcast: true)
        do {
            listen = try UDPSocket(port: Ports.beacon, reusePort: true)
        } catch {
            sock.close(); throw error
        }
        targets = Master.beaconHosts(broadcast: broadcast, extra: extraTargets, interfaces: [])
            .map { UDPSocket.address($0, Ports.beacon) }
        useInterfaces = broadcast == Master.anyBroadcast
        extraHosts = extraTargets
        if let initial {
            schedule = initial
            if let c = initial.cycle, c > 0 { inherited = (c, hostNow() + forgetAfter) }
        } else {
            schedule = Schedule(epoch: Int(Date().timeIntervalSince1970), playing: false,
                                anchorHost: hostNow(), anchorMedia: transport.currentPosition())
        }
        transport.clockOffset = { 0 }
        transport.schedule = schedule
        showServer = try? ShowServer()   // without it the master still runs, it just announces no show

        sock.onReceive = { [weak self] data, from in
            let t2 = hostNow()
            guard let self, let m = Message.decode(data), m.k == "p" else { return }
            let key = UDPSocket.hostString(from) + ":" + String(from.sin_port)
            if let d = m.dur, d.isFinite, d > 0, d < 86_400 {
                self.lock.lock(); self.reported[key] = (d, t2); self.lock.unlock()
            }
            // A follower older than v0.3.3 sends no name or version: list it by its address with
            // version "?", so the master can tell an old Mac is there.
            do {
                let n = m.name ?? UDPSocket.hostString(from)
                let ver = m.ver ?? "?"
                // iOS SyncFollower 0.2.1 sends no os yet but marks its version "-ios".
                let os = (m.os ?? (ver.hasSuffix("-ios") ? "ios" : nil)).map { String($0.prefix(8)) }
                let p = Peer(name: String(n.prefix(40)), ver: String((m.ver ?? "?").prefix(30)),
                             err: m.err.flatMap { $0.isFinite ? $0 : nil }, warn: m.warn.map { String($0.prefix(60)) },
                             file: m.file, seat: m.seat.map { String($0.prefix(40)) }, os: os, at: t2)
                self.lock.lock(); self.peerTable[key] = p; self.lock.unlock()
            }
            var reply = Message(k: "q")
            reply.id = m.id; reply.t1 = m.t1; reply.t2 = t2
            reply.t3 = hostNow()
            self.sock.send(reply.encoded(), to: from)
        }
        // Answer pings off the main thread so the UI never delays them.
        sock.start(queue: DispatchQueue(label: "master.clock", qos: .userInteractive))

        listen.onReceive = { [weak self] data, _ in
            guard let self, let m = Message.decode(data), m.k == "b",
                  let mid = m.mid, mid != self.id, let since = m.since else { return }
            if since > self.since || (since == self.since && mid > self.id) {
                DispatchQueue.main.async { self.onDemote?() }
            }
        }
        listen.start(queue: DispatchQueue(label: "master.listen"))

        timer = Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { [weak self] _ in
            self?.updateCycle()
            self?.announce()
        }
        // Keep announcing while a panel is open or a slider is held.
        if let t = timer { RunLoop.main.add(t, forMode: .common) }
        updateCycle()
        announce()
    }

    func stop() {
        timer?.invalidate(); timer = nil
        sock.close(); listen.close()
        showServer?.close(); showServer = nil
    }

    /// The show to hand out (nil = none). Main thread.
    func setSharedShow(_ p: ShowShare.Payload?) {
        guard let server = showServer else { sharedRef = nil; return }
        server.setPayload(p)
        sharedRef = p?.ref
    }

    /// The movies and mask images (full paths) handed out with GET /footage (main thread, with the show).
    func setFootage(_ paths: [String]) {
        showServer?.footage.set(paths)
    }

    /// The list of every machine, handed to followers with GET /devices (main thread; about once a second).
    /// This Mac's own row first, then the followers heard in the last 3 s.
    func setDevices(own: DeviceInfo) {
        guard let server = showServer else { return }
        var list = [own]
        for p in peers.prefix(ShowShare.maxDevices - 1) {
            list.append(DeviceInfo(name: p.name, os: p.os, seat: p.seat, ver: p.ver,
                                   err: p.err.map { ($0 * 10).rounded() / 10 }, warn: p.warn, master: nil))
        }
        server.setDevices(try? JSONEncoder().encode(DeviceList(devices: list)))
    }

    private let sendQueue = DispatchQueue(label: "master.send", qos: .userInteractive)

    /// Sent off the main thread, so the window never waits for the network.
    private func announce() {
        var m = Message(k: "b", s: schedule)
        m.mid = id; m.since = since; m.file = fileLabel()
        if ident() { m.ident = true }
        if let r = sharedRef { m.sh = r }
        if showServer != nil { m.dv = Int(ShowShare.port) }
        if !name.isEmpty { m.name = name }
        if !ver.isEmpty { m.ver = ver }
        let data = m.encoded()
        let targets = self.targets, sock = self.sock, extra = self.extraHosts
        sendQueue.async { [weak self] in
            guard let self else { return }
            // Re-read the interfaces every few seconds: a cable or Internet Sharing can come and go.
            let now = hostNow()
            if self.useInterfaces, now - self.ifaceAt > 5 {
                self.ifaceAt = now
                let fixed = Master.beaconHosts(broadcast: Master.anyBroadcast, extra: extra, interfaces: []).count
                self.ifaceTargets = Master.beaconHosts(broadcast: Master.anyBroadcast, extra: extra,
                                                       interfaces: UDPSocket.interfaceBroadcasts())
                    .dropFirst(fixed).map { UDPSocket.address($0, Ports.beacon) }
            }
            for t in targets + self.ifaceTargets { sock.send(data, to: t) }
        }
    }

    /// Keep the common loop length up to date (the longest clip on any Mac, or the show's fixed
    /// length). When it changes, the loop restarts from the current position on every Mac.
    private func updateCycle() {
        let p = loopPolicy()
        var want: Double? = nil
        if p.together {
            if p.fixed > 0 {
                want = max(p.fixed, Show.minLoop)
            } else {
                let now = hostNow()
                lock.lock()
                reported = reported.filter { now - $0.value.at < forgetAfter }
                var longest = reported.values.map(\.dur).max() ?? 0
                lock.unlock()
                longest = max(longest, transport.longest)
                if let i = inherited { if now < i.until { longest = max(longest, i.dur) } else { inherited = nil } }
                want = longest > 0 ? longest : nil
            }
        }
        guard abs((schedule.cycle ?? 0) - (want ?? 0)) > 0.0005 else { return }
        var s = schedule
        s.epoch += 1
        let at = hostNow() + (s.playing ? 0.3 : 0)
        // Continue from where the loop is now: the timeline wrapped by the old loop length.
        var t = transport.timeline(atLocal: at) ?? 0
        let old = (schedule.cycle ?? 0) > 0 ? schedule.cycle! : transport.longest
        if old > 0 { t = t.truncatingRemainder(dividingBy: old) }
        if let c = want, c > 0 { t = t.truncatingRemainder(dividingBy: c) }
        s.anchorMedia = max(0, t)
        s.anchorHost = at
        s.cycle = want
        set(s)
    }

    private func set(_ s: Schedule) {
        schedule = s
        transport.schedule = s
        announce()
    }

    /// Current timeline position by the schedule (not wrapped: each clip wraps by its own length).
    func position() -> Double { transport.timeline(atLocal: hostNow()) ?? 0 }

    func togglePlay() { schedule.playing ? pause() : play() }

    func play() {
        guard !schedule.playing else { return }
        var s = schedule
        s.epoch += 1
        s.anchorMedia = position()
        s.anchorHost = hostNow() + 0.3   // give every follower time to hear it
        s.playing = true
        set(s)
    }

    func pause() {
        guard schedule.playing else { return }
        var s = schedule
        s.epoch += 1
        s.anchorMedia = position()
        s.anchorHost = hostNow()
        s.playing = false
        set(s)
    }

    func jump(to media: Double) {
        var s = schedule
        s.epoch += 1
        // Wrap by the loop length, so a jump past the end lands near the start.
        let d = transport.duration
        var t = max(0, media)
        if d > 0 { t = t.truncatingRemainder(dividingBy: d) }
        s.anchorMedia = t
        s.anchorHost = hostNow() + 0.3
        set(s)
    }

    func jump(by delta: Double) { jump(to: position() + delta) }
}

/// Follower: listens for the master's beacon, measures the clock, plays the schedule.
/// Follows the newest master; switches to another only if that one is newer or the
/// current one has been silent for more than `switchSilence` (5 s, Akira 2026-12-01: a 1 s gap on a
/// relayed link made followers flip to a stopped master nearby).
final class Follower {
    /// How long the followed master may be silent before another (older) master is taken.
    static let switchSilence: Double = 5.0
    let transport: Transport
    let clock = ClockSync()
    private let beaconSock: UDPSocket
    private let clockSock: UDPSocket
    private var masterAddr: sockaddr_in?
    private(set) var masterHost = "-"
    private(set) var masterID: String?
    private var masterSince: Double = 0
    private(set) var masterFile: String?
    /// The master asks every Mac to show its name and screen numbers.
    private(set) var masterIdent = false
    /// The master's name from its beacon (nil from a master older than v0.3.2).
    private(set) var masterName: String?
    /// The master's app version (nil from a master older than v0.3.3).
    private(set) var masterVer: String?
    /// What this Mac tells the master in each ping (main thread): name, version, offset, problem, movies.
    var report: () -> (name: String, ver: String, err: Double?, warn: String?, file: String, seat: String?) = { ("", "", nil, nil, "", nil) }
    private var lastBeacon: Double = 0
    /// Show sharing: called on the main thread with the show fetched from the master.
    var onShow: ((Data, ShowRef) -> Void)?
    private var appliedRev: String?
    /// Device list (docs/protocol.md "Device list"): asked for only while something shows it. Called on
    /// the main thread with the master's list, or nil when it could not be had.
    var wantDevices: () -> Bool = { false }
    var onDevices: (([DeviceInfo]?) -> Void)?
    /// The master's address and its TCP service port, on every beacon (main thread): footage is fetched from there.
    var onMasterHost: ((String, Int) -> Void)?
    private var fetchingDevices = false
    private var nextDevicesAt = 0.0
    private var fetching = false
    private var nextFetchAt = 0.0
    private let fetchQueue = DispatchQueue(label: "follower.showfetch", qos: .utility)
    private var pingID = 0              // guarded by lock
    /// Pongs with an id at or below this belong to an earlier master (guarded by lock).
    private var generationStart = 0
    /// Largest master priority heard from any beacon (to outrank it when taking over).
    private(set) var highestSince: Double = 0
    /// False until the clock to the current master is learned and its schedule taken on.
    /// Until then the previous schedule keeps playing with the previous offset (main thread).
    private var adopted = false
    private var provisional: Double?
    private var timer: Timer?
    private let queue = DispatchQueue(label: "follower.net", qos: .userInteractive)
    private let lock = NSLock()

    /// provisionalOffset: the offset the node's current schedule is in (0 when this Mac was
    /// the master), so playback continues while the clock to the new master is learned.
    init(transport: Transport, provisionalOffset: Double?) throws {
        self.transport = transport
        provisional = provisionalOffset
        beaconSock = try UDPSocket(port: Ports.beacon, reusePort: true)
        clockSock = try UDPSocket(port: 0)
        transport.clockOffset = { [weak self] in
            guard let self else { return nil }
            if !self.adopted { return self.provisional }
            self.lock.lock(); defer { self.lock.unlock() }
            return self.clock.ready ? self.clock.offset : nil
        }

        beaconSock.onReceive = { [weak self] data, from in
            guard let self, let m = Message.decode(data), m.k == "b", let s = m.s else { return }
            let host = UDPSocket.hostString(from)
            DispatchQueue.main.async {
                let mid = m.mid ?? host, since = m.since ?? 0
                let now = hostNow()
                self.highestSince = max(self.highestSince, since)
                if mid != self.masterID {
                    let newer = since > self.masterSince
                    let silent = now - self.lastBeacon > Follower.switchSilence
                    guard self.masterID == nil || newer || silent else { return }
                    // Keep playing the current schedule with the offset it is in until the
                    // clock to the new master is known.
                    self.provisional = transport.schedule != nil ? transport.clockOffset() : nil
                    self.adopted = false
                    self.masterID = mid
                    self.masterSince = since
                    self.onDevices?(nil)
                    self.lock.lock()
                    self.clock.reset()
                    self.generationStart = self.pingID
                    self.lock.unlock()
                }
                self.lastBeacon = now
                self.masterHost = host
                self.masterFile = m.file
                self.masterIdent = m.ident ?? false
                self.masterName = m.name
                self.masterVer = m.ver
                self.masterAddr = UDPSocket.withPort(from, Ports.clock)
                if let sh = m.sh { self.fetchShow(sh, host: host) }
                if let port = m.dv ?? m.sh?.port { self.onMasterHost?(host, port) }
                if let dv = m.dv { self.fetchDevices(port: dv, host: host) } else { self.onDevices?(nil) }   // an older master has no list
                if !self.adopted {
                    self.lock.lock(); let ready = self.clock.ready; self.lock.unlock()
                    if ready { self.adopted = true; self.provisional = nil }
                }
                if self.adopted && transport.schedule != s { transport.schedule = s }
            }
        }
        clockSock.onReceive = { [weak self] data, _ in
            let t4 = hostNow()
            guard let self, let m = Message.decode(data), m.k == "q", let id = m.id,
                  let t1 = m.t1, let t2 = m.t2, let t3 = m.t3 else { return }
            self.lock.lock()
            // Drop late answers from the previous master: their times are in another clock.
            guard id > self.generationStart else { self.lock.unlock(); return }
            self.clock.add(t1: t1, t2: t2, t3: t3, t4: t4)
            self.lock.unlock()
        }
        beaconSock.start(queue: queue)
        clockSock.start(queue: queue)

        timer = Timer.scheduledTimer(withTimeInterval: 0.1, repeats: true) { [weak self] _ in
            self?.pingIfDue()
        }
        if let t = timer { RunLoop.main.add(t, forMode: .common) }
    }

    /// Fetch the master's show when its rev is new (at most once a second, 2 s later after a failure).
    private func fetchShow(_ ref: ShowRef, host: String) {
        guard onShow != nil, ref.rev != appliedRev, !fetching, hostNow() >= nextFetchAt else { return }
        fetching = true
        nextFetchAt = hostNow() + 1
        fetchQueue.async { [weak self] in
            let data = ShowFetch.fetch(host: host, ref: ref)
            DispatchQueue.main.async {
                guard let self else { return }
                self.fetching = false
                if let data {
                    self.appliedRev = ref.rev
                    self.onShow?(data, ref)
                } else {
                    self.nextFetchAt = hostNow() + 2
                }
            }
        }
    }

    /// Ask the master for its list of machines, once every 2 s while something shows it (1 s later after a failure).
    private func fetchDevices(port: Int, host: String) {
        guard onDevices != nil, !fetchingDevices, hostNow() >= nextDevicesAt, wantDevices() else { return }
        fetchingDevices = true
        nextDevicesAt = hostNow() + 2
        let expectMaster = masterID
        fetchQueue.async { [weak self] in
            let list = ShowFetch.fetchDevices(host: host, port: port)
            DispatchQueue.main.async {
                guard let self else { return }
                self.fetchingDevices = false
                if self.masterID != expectMaster { return }   // the master changed meanwhile: that list is another show's
                if list == nil { self.nextDevicesAt = hostNow() + 1 }
                self.onDevices?(list)
            }
        }
    }

    func stop() {
        timer?.invalidate(); timer = nil
        beaconSock.close(); clockSock.close()
    }

    /// The master's schedule converted to this Mac's clock (to take over as master).
    func localSchedule() -> Schedule? {
        guard var s = transport.schedule, let off = transport.clockOffset() else { return nil }
        s.anchorHost -= off
        return s
    }

    var masterAlive: Bool { masterID != nil && hostNow() - lastBeacon < 1.0 }

    private var tickCount = 0
    private func pingIfDue() {
        guard let addr = masterAddr else { return }
        tickCount += 1
        lock.lock()
        let n = clock.count
        // Fast pings while learning the clock, then every 0.5 s.
        if n >= 40 && tickCount % 5 != 0 { lock.unlock(); return }
        pingID += 1
        let id = pingID
        lock.unlock()
        let dur = transport.longest
        let rep = report()
        let sock = clockSock
        // Stamp and send on the network queue (off the main thread, no wait between them).
        queue.async {
            var m = Message(k: "p")
            m.id = id
            m.dur = dur > 0 ? dur : nil
            m.os = "mac"
            if !rep.name.isEmpty { m.name = rep.name; m.ver = rep.ver; m.err = rep.err; m.warn = rep.warn; m.file = rep.file; m.seat = rep.seat }
            m.t1 = hostNow()
            sock.send(m.encoded(), to: addr)
        }
    }

    var stats: (offset: Double, rtt: Double, ready: Bool) {
        lock.lock(); defer { lock.unlock() }
        return (clock.offset, clock.rtt, clock.ready)
    }
}
