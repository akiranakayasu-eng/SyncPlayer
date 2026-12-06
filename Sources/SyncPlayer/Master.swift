import Foundation
import Darwin

/// What the master needs from the player: the Mac's Transport, or the iOS player (no AppKit, Metal or SwiftUI here,
/// so iOS can use this file as it is).
protocol MasterClock: AnyObject {
    var schedule: Schedule? { get set }
    var clockOffset: () -> Double? { get set }
    /// The longest clip (s), for the automatic common loop.
    var longest: Double { get }
    /// The loop length a jump wraps by (s).
    var duration: Double { get }
    func timeline(atLocal h: Double) -> Double?
    func currentPosition() -> Double
}

/// Master: owns the schedule, answers clock pings, announces the schedule.
/// Any Mac can become master. If it hears a newer master, it steps down (onDemote).
final class Master {
    /// The shortest common loop (seconds); the show uses the same (Show.minLoop).
    static let minLoop = 0.5

    let transport: MasterClock
    let id = UUID().uuidString
    /// Priority: the newest master wins. Given by the caller as larger than any master this
    /// Mac has heard of, so a Mac whose wall clock is behind can still take over.
    let since: Double
    private let sock: UDPSocket?         // clock answers + beacon sending (nil when sync is off)
    private let listen: UDPSocket?       // hears other masters' beacons (nil when sync is off)
    /// false: sync is off (docs/design/sync-onoff-passphrase.md). This Mac plays on its own clock and opens no
    /// socket, no Bonjour service and no TCP service, and sends and hears nothing.
    let networked: Bool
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
    /// iPhones and iPads cannot hear broadcast without an entitlement Apple grants on request, so they find
    /// a master by Bonjour (`_syncplayer._udp`, docs/protocol.md "Finding a master without broadcast") and
    /// ping it; the master then sends its beacon to each of them by unicast too (guarded by lock).
    static let bonjourType = "_syncplayer._udp."
    private var bonjour: NetService?
    private var unicastTo: [String: (addr: sockaddr_in, at: Double)] = [:]
    /// How long a device that stopped pinging still gets the beacon.
    static let unicastFor = 10.0
    /// Devices that get the beacon by unicast as well: the iOS app (its pings say os "ios", or an older
    /// version only ends its version with "-ios"). Others hear the broadcast.
    static func wantsUnicast(os: String?, ver: String?) -> Bool {
        os == "ios" || (os == nil && (ver ?? "").hasSuffix("-ios"))
    }
    /// Ask every Mac to show its name and screen numbers (read when announcing).
    var ident: () -> Bool = { false }
    /// Seats the master has given to machines (name → seat name), sent in every beacon.
    var assign: () -> [String: String] = { [:] }
    /// The screen each one-screen machine plays (machine name → screen id), sent in every beacon.
    var screenAssign: () -> [String: String] = { [:] }
    /// The seat and screen the master is editing when it looks at another seat (seat name, screen id), sent in every beacon.
    var editing: () -> [String]? = { nil }
    /// This Mac's name and app version, sent in the beacon.
    var name = ""
    var ver = ""
    /// What each follower last told in its pings (by address and port), for the list of all Macs.
    struct Peer: Equatable { var name: String; var ver: String; var err: Double?; var warn: String?; var file: String?; var seat: String? = nil
        /// false: the follower says this seat is only its default (nil: it does not say, so treat it as chosen).
        var seatChosen: Bool? = nil
        /// 1: a one-screen device (Pi box, iOS): it plays only the screen the master picks for it.
        var screens: Int? = nil
        /// The screen id the one-screen machine says it plays now (its own pick on the device).
        var screen: String? = nil
        /// [layer id, clip id] the device picked on itself.
        var layerPick: [String]? = nil
        /// [machine, seat]: this follower asks the master to move that machine.
        var moveReq: [String]? = nil
        /// [nonce, op, seat, arg]: this follower asks the master to change the show's seats.
        var seatReq: [String]? = nil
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
    init(transport: MasterClock, broadcast: String, extraTargets: [String], initial: Schedule?, since: Double,
         fileLabel: @escaping () -> String, loopPolicy: @escaping () -> (together: Bool, fixed: Double),
         networked: Bool = true) throws {
        self.networked = networked
        self.transport = transport
        self.since = since
        self.fileLabel = fileLabel
        self.loopPolicy = loopPolicy
        if networked {
            let s = try UDPSocket(port: Ports.clock, broadcast: true)
            let l: UDPSocket
            do {
                l = try UDPSocket(port: Ports.beacon, reusePort: true)
            } catch {
                s.close(); throw error
            }
            sock = s; listen = l
        } else {
            sock = nil; listen = nil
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
        if networked {
            showServer = try? ShowServer()   // without it the master still runs, it just announces no show
            let ns = NetService(domain: "local.", type: Master.bonjourType, name: "SyncPlayer " + String(id.prefix(8)), port: Int32(Ports.clock))
            ns.publish()
            bonjour = ns
        }

        sock?.onReceive = { [weak self] data, from in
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
                             file: m.file, seat: m.seat.map { String($0.prefix(40)) }, seatChosen: m.sc, screens: m.screens, screen: m.scr.map { String($0.prefix(40)) }, layerPick: m.lk.map { Array($0.prefix(2)).map { String($0.prefix(60)) } }, moveReq: m.mv.map { Array($0.prefix(2)).map { String($0.prefix(40)) } }, seatReq: m.rq.map { Array($0.prefix(4)).map { String($0.prefix(40)) } }, os: os, at: t2)
                self.lock.lock()
                self.peerTable[key] = p
                if Master.wantsUnicast(os: m.os, ver: m.ver) { self.unicastTo[key] = (UDPSocket.withPort(from, Ports.beacon), t2) }
                self.lock.unlock()
            }
            var reply = Message(k: "q")
            reply.id = m.id; reply.t1 = m.t1; reply.t2 = t2
            reply.t3 = hostNow()
            self.sock?.send(reply.encoded(), to: from)
        }
        // Answer pings off the main thread so the UI never delays them.
        sock?.start(queue: DispatchQueue(label: "master.clock", qos: .userInteractive))

        listen?.onReceive = { [weak self] data, _ in
            guard let self, let m = Message.decode(data), m.k == "b",
                  let mid = m.mid, mid != self.id, let since = m.since else { return }
            if since > self.since || (since == self.since && mid > self.id) {
                DispatchQueue.main.async { self.onDemote?() }
            }
        }
        listen?.start(queue: DispatchQueue(label: "master.listen"))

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
        sock?.close(); listen?.close()
        showServer?.close(); showServer = nil
        bonjour?.stop(); bonjour = nil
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
        guard networked else { return }   // sync off: nothing is sent
        var m = Message(k: "b", s: schedule)
        m.mid = id; m.since = since; m.file = fileLabel()
        if ident() { m.ident = true }
        let a = assign(); if !a.isEmpty { m.sa = a }
        let sa = screenAssign(); if !sa.isEmpty { m.ss = sa }
        if let e = editing() { m.se = e }
        if let r = sharedRef { m.sh = r }
        if showServer != nil { m.dv = Int(ShowShare.port) }
        if !name.isEmpty { m.name = name }
        if !ver.isEmpty { m.ver = ver }
        let data = m.encoded()
        let now = hostNow()
        lock.lock()
        unicastTo = unicastTo.filter { now - $0.value.at < Master.unicastFor }
        let targets = self.targets + unicastTo.values.map { $0.addr }, sockOpt = self.sock
        lock.unlock()
        guard let sock = sockOpt else { return }
        let extra = extraHosts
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
                want = max(p.fixed, Master.minLoop)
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

