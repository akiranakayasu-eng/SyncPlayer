import Foundation
import Darwin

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
    /// Another machine's presence message (`h`), called off the main thread.
    var onPresence: ((Message) -> Void)?
    /// Whether this Mac's seat was chosen (nil: the show has one seat), sent in pings as `sc`.
    var seatChosen: () -> Bool? = { nil }
    /// [machine, seat] to ask the master to move (Seat Map on this follower); nil = none.
    var seatRequest: () -> [String]? = { nil }
    var moveRequest: () -> [String]? = { nil }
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
    /// The seats the master gave to machines (beacon `sa`).
    var onSeatAssign: (([String: String]) -> Void)?
    /// The seat and screen the master is editing (beacon `se`).
    var onEditing: (([String]) -> Void)?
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
            guard let self, let m = Message.decode(data) else { return }
            if m.k == "h" { self.onPresence?(m); return }   // another machine saying it is here
            if m.k == "cq" || m.k == "lv" { DispatchQueue.main.async { self.receiveCueMessage(m) }; return }   // timed cue command / live values (docs/design/cue-runtime.md, live-values.md)
            guard m.k == "b", let s = m.s else { return }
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
                    self.resetCues()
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
                if let a = m.sa { self.onSeatAssign?(a) }
                if let e = m.se { self.onEditing?(e) }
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
            self?.drainCues()   // a safety net: each command also has its own timer for its exact time
        }
        if let t = timer { RunLoop.main.add(t, forMode: .common) }
    }

    // MARK: Cue commands and live values (main thread; docs/design/cue-runtime.md, docs/design/live-values.md)

    /// What to do to the cue layers, called on the main thread when a command's time has come.
    var onCueActions: (([CueAction]) -> Void)?
    private var cueQueue = CueQueue()
    private var cueRuntime = CueRuntime()
    private var liveValues = LiveValues()
    /// Why the last refused cue command or live message was refused (for the debug view); nil = none yet.
    private(set) var cueRefused: String?

    private func resetCues() {
        cueQueue.clear(); cueRuntime = CueRuntime(); liveValues.clear()
    }

    /// A `cq` or `lv` arrived. Only the current master's, and only once its clock is known.
    private func receiveCueMessage(_ m: Message) {
        guard adopted, let mid = m.mid, mid == masterID, let seq = m.seq else { return }
        lock.lock(); let ready = clock.ready, off = clock.offset; lock.unlock()
        guard ready else { return }
        let now = hostNow()
        if m.k == "cq" {
            guard let cmd = m.cmd else { return }
            if let r = cueQueue.offer(seq: seq, cmd: cmd, now: now, offset: off, mySeat: report().seat) {
                if r != .duplicate { cueRefused = "cq \(r)" }
                return
            }
            let due = (cmd.at.map { $0 - off } ?? now) - now
            // Just after its time, so the queue does not find it early.
            DispatchQueue.main.asyncAfter(deadline: .now() + max(0, due) + 0.0005) { [weak self] in self?.drainCues() }
        } else if let t = m.t, let v = m.v {
            if let r = liveValues.offer(seq: seq, t: t, values: v, now: now, offset: off) { cueRefused = "lv \(r)" }
        }
    }

    /// Run the commands whose time has come.
    private func drainCues() {
        for due in cueQueue.takeDue(now: hostNow()) {
            let running = cueRuntime.running
            let actions = cueRuntime.actions(for: due)
            for a in actions {
                switch a {
                case .stop(let cue): liveValues.forget("cue:\(cue).opacity")
                case .panic("stop"): for cue in running { liveValues.forget("cue:\(cue).opacity") }
                default: break
                }
            }
            if !actions.isEmpty { onCueActions?(actions) }
        }
    }

    /// The renderer says a cue layer ended on its own.
    func cueEnded(_ cue: String) {
        cueRuntime.ended(cue: cue); liveValues.forget("cue:\(cue).opacity")
    }

    /// The live opacity of a cue layer now (nil = no live value: draw `base`, what the cue itself set).
    func liveOpacity(cue: String, base: Double) -> Double? {
        liveValues.value(for: "cue:\(cue).opacity", now: hostNow(), base: base)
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
        let sc = seatChosen()
        let mv = moveRequest()
        let rq = seatRequest()
        let sock = clockSock
        // Stamp and send on the network queue (off the main thread, no wait between them).
        queue.async {
            var m = Message(k: "p")
            m.id = id
            m.dur = dur > 0 ? dur : nil
            m.os = "mac"
            if !rep.name.isEmpty { m.name = rep.name; m.ver = rep.ver; m.err = rep.err; m.warn = rep.warn; m.file = rep.file; m.seat = rep.seat; m.sc = sc }
            m.mv = mv
            m.rq = rq
            m.t1 = hostNow()
            sock.send(m.encoded(), to: addr)
        }
    }

    var stats: (offset: Double, rtt: Double, ready: Bool) {
        lock.lock(); defer { lock.unlock() }
        return (clock.offset, clock.rtt, clock.ready)
    }
}
