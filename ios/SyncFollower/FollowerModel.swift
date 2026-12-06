import Foundation
import AVFoundation
import UIKit

/// iOS player: follows a SyncPlayer master (protocol 1, docs/protocol.md) or is the master itself (Master
/// button, 0.3.0), opens a .syncshow from Documents, is one seat of it (chosen and remembered per show), and
/// plays that seat's first Screen: its layers (order, visible, opacity) and sound. No warp / crop / mask / blend yet.
final class FollowerModel: ObservableObject {
    static let version = "0.3.0-ios"

    /// What the shared Master needs from this player: the seat's clips and the schedule it plays by.
    final class Clock: MasterClock {
        var schedule: Schedule?
        var clockOffset: () -> Double? = { 0 }
        var clips: () -> [ClipNode] = { [] }
        var longest: Double { clips().map(\.duration).max() ?? 0 }
        var duration: Double { (schedule?.cycle ?? 0) > 0 ? schedule!.cycle! : longest }
        func timeline(atLocal h: Double) -> Double? { schedule?.timeline(local: h, offset: clockOffset() ?? 0) }
        func currentPosition() -> Double { timeline(atLocal: hostNow()) ?? 0 }
    }

    struct LayerView: Identifiable {
        let id: String; let player: AVPlayer; let opacity: Double; var cut: ShowFile.Cut? = nil
        var node: ClipNode? = nil; var look = DisplaySettings(); var maskURL: URL? = nil; var maskInvert = false
        /// True when this layer needs the GPU (anything the plain player cannot do).
        var needsGPU: Bool { look != DisplaySettings() || maskURL != nil }
    }

    @Published var status = "Waiting for a master…"
    @Published var detail = ""
    @Published var myIPs = ""
    /// Big name card while the master has N on (nil: hidden), like the Mac's name and display number.
    @Published var identText: String?
    @Published var shows: [URL] = []
    @Published var showTitle = "Test clip"
    @Published var seats: [ShowFile.Seat] = []
    @Published var seatID = ""
    @Published var layers: [LayerView] = []
    /// The Screen's edge blend, and the Metal renderer (set by StageView) for the load line.
    @Published var blend = ShowFile.Blend()
    var stageRenderer: StageRenderer?
    /// Draw the layers on the GPU (warp, crop, mask, blend, ...) when any layer or the Screen needs it and Metal works.
    var useStage: Bool { StageGPU.shared != nil && (blend.isOn || layers.contains { $0.needsGPU }) }
    /// One line per layer for the info panel (front first), so the seat's content is visible.
    @Published var layerInfo: [String] = []
    /// This device is the master (Master button): it keeps the schedule, the others follow it.
    @Published var isMaster = false
    @Published var masterPlaying = false

    private var master: Master?
    private let masterClock = Clock()
    /// Sync (docs/design/sync-onoff-passphrase.md): off (No-Sync, the default) opens no socket, asks no Bonjour
    /// question, advertises nothing, and plays alone. Read at launch; changed in Sync Settings, effective after reopening.
    /// What was chosen in Sync Settings (can be on while there is no passphrase yet).
    static var syncWanted: Bool { UserDefaults.standard.bool(forKey: "syncEnabled") }
    /// Fixed at launch (a change in Sync Settings takes effect when the app is opened again). Sync needs the room's
    /// passphrase (Keychain); without it the app stays No-Sync. Opens the room (protocol 2) before any socket exists.
    static let syncOn: Bool = {
        guard syncWanted, let p = SyncPassphrase.load() else { return false }
        Sp2Session.current = Sp2Session(passphrase: p)
        return true
    }()
    private let finder: MasterFinder? = FollowerModel.syncOn ? MasterFinder() : nil
    private var amMaster = false            // guarded by lock (read on the network queue)
    private var nextHello = 0.0
    // Footage from the master (docs/protocol.md "Footage sharing"): only for a show received from it.
    /// A one-screen device: plays only the Screen the master picks for this machine (beacon `ss`), else the seat's first Screen.
    private var wantScreen: String? = nil
    /// Clips the user picked for a layer on this device (layer id -> clip id), shown at once; the master's show replaces them when it takes the pick.
    private var clipOverride: [String: String] = [:]
    private var lastPickSent: [String]? = nil
    private var lastPickAt = Date.distantPast
    struct LayerRow: Identifiable { let id: String; let text: String; let clipID: String }
    @Published var layerRows: [LayerRow] = []
    @Published var clipChoices: [ScreenItem] = []     // the show's movies (id, file name)
    /// Replace the movie of one layer (Mac's "Layer clip"): shown here now, and sent to the master in the ping (`lk`); the later pick wins.
    func pickLayerClip(_ layerID: String, _ clipID: String) {
        guard !layerID.isEmpty else { return }
        clipOverride[layerID] = clipID
        lastPickSent = [layerID, clipID]; lastPickAt = Date()
        reloadSeat()
    }
    /// While this device is the master: the movie the common loop length follows (nil = the longest movie, like the Mac's "Longest Clip").
    @Published var loopClipID: String? = nil
    struct LoopItem: Identifiable { let id: String; let name: String; let seconds: Double }
    /// The movies of this seat with their lengths, for the Loop menu.
    var loopItems: [LoopItem] {
        nodes.filter { $0.duration > 0 }.map { n in
            LoopItem(id: n.id, name: show?.clips.first { $0.id == n.id }.map { ($0.path as NSString).lastPathComponent } ?? "test.mp4", seconds: n.duration)
        }
    }
    /// What the master loops by: the chosen movie's length (0 = the longest movie of all).
    private var loopFixed: Double { loopClipID.flatMap { id in nodes.first { $0.id == id }?.duration } ?? 0 }
    func chooseLoopClip(_ id: String?) { loopClipID = id }
    private var lastSS: String? = nil            // the master's pick as last seen in a beacon: only a CHANGE of it moves this device (the later pick wins)
    struct ScreenItem: Identifiable { let id: String; let name: String }
    /// The seat's Screens (shown as a menu only when there are several) and the one played now (also sent in pings).
    @Published var screenItems: [ScreenItem] = []
    @Published var playingScreen: String = ""
    /// Says "I am here" over Bonjour (an iPhone/iPad cannot broadcast the `h` presence message); updated when seat or name changes.
    private let advert = PresenceAdvert()
    private var advertSig = ""
    private let footage = FootageFetcher()
    private var footageWants: [FootageFetcher.Want] = []
    private var footageStatus: String?
    /// Different movies that are complete and wait for the loop to start again (or a pause).
    private var pendingSwaps = Set<String>()

    private var show: ShowFile?
    private var nodes: [ClipNode] = []
    private var audioNodeID: String?

    private let beaconSock: UDPSocket?
    private let clockSock: UDPSocket?
    private let queue = DispatchQueue(label: "follower.net", qos: .userInteractive)
    private let lock = NSLock()
    private var f = FollowerCore()          // guarded by lock
    private var masterAddr: sockaddr_in?    // guarded by lock
    private var timer: Timer?
    private var tick = 0
    private var lastErr = 0.0
    private var maxAbsErr = 0.0
    private var loops = 0
    private var lastCycleIndex = -1
    private var logHandle: FileHandle?
    // Show sharing (main thread): the master's show rev open here, the last one heard, a fetch under
    // way, a rev not to fetch again before a time, and the folder of the show opened here by hand
    // (the received show's movies are looked up there by name).
    private var haveRev: String?
    private var lastHeardRev: String?
    private var fetching = false
    private var skipRev: (rev: String, until: Double)?
    private var nextFetch = 0.0
    private var ownFolder: URL?
    // Device list (main thread, docs/protocol.md "Device list"): every machine, from the master,
    // asked for every 2 s while the info panel shows it.
    @Published var devices: [DeviceInfo] = []
    var listShown = true
    private var devFrom: (host: String, port: Int, mid: String)?
    private var devMid: String?
    private var devAsking = false
    private var devNextAsk = 0.0
    private var devGotAt = 0.0
    private var lastLog = 0.0

    /// The seat the master last gave this iPad (so a seat chosen by hand afterwards stays).
    private var lastAssign: String?
    /// Whether the seat was chosen (false: only the default); sent in pings.
    private var seatIsChosen = true
    var seatName: String { seats.first(where: { $0.id == seatID })?.name ?? "test" }

    init() {
        if Self.syncOn {
            beaconSock = (try? UDPSocket(port: Ports.beacon, reusePort: true)) ?? { fatalError("beacon port") }()
            clockSock = (try? UDPSocket(port: 0)) ?? { fatalError("clock socket") }()
        } else {
            beaconSock = nil; clockSock = nil
        }
        try? AVAudioSession.sharedInstance().setCategory(.playback)
        try? AVAudioSession.sharedInstance().setActive(true)
        UIApplication.shared.isIdleTimerDisabled = true
        openLog()
        beaconSock?.onReceive = { [weak self] data, from in
            guard let self, let m = Message.decode(data), m.k == "b" else { return }
            let host = UDPSocket.hostString(from), now = hostNow()
            self.lock.lock()
            if self.amMaster {
                self.lock.unlock()
                // A newer master (on Wi-Fi the master's own listener may not get unicast beacons): step down.
                if let mid = m.mid, let since = m.since {
                    DispatchQueue.main.async {
                        guard let me = self.master, mid != me.id, since > me.since || (since == me.since && mid > me.id) else { return }
                        self.stopMaster(status: "Another master took over")
                    }
                }
                return
            }
            // only the master being followed decides where pings go (a dropped beacon must not redirect them)
            let followed = self.f.onBeacon(m, from: host, now: now)
            if followed { self.masterAddr = UDPSocket.withPort(from, Ports.clock) }
            self.lock.unlock()
            if followed {
                let sh = m.sh, dv = m.dv, mid = m.mid ?? host
                DispatchQueue.main.async {
                    if let sh {
                        self.heardShow(sh, host: host)
                        if self.haveRev == sh.rev, !self.footageWants.isEmpty, self.master == nil {
                            self.footage.update(host: host, port: sh.port, wants: self.footageWants)
                        }
                    }
                    self.heardDevices(port: dv, host: host, mid: mid)
                }
            }
        }
        clockSock?.onReceive = { [weak self] data, _ in
            let t4 = hostNow()
            guard let self, let m = Message.decode(data), m.k == "q" else { return }
            self.lock.lock(); self.f.onPong(m, t4: t4); self.lock.unlock()
        }
        beaconSock?.start(queue: queue)
        clockSock?.start(queue: queue)
        myIPs = Self.localIPs().joined(separator: "  ")
        footage.onStatus = { [weak self] st in self?.footageStatus = st }
        footage.onFile = { [weak self] _ in self?.reloadSeat() }
        footage.onReplace = { [weak self] path in self?.pendingSwaps.insert(path) }
        refreshShows()
        if let u = UserDefaults.standard.string(forKey: "lastShow"), FileManager.default.fileExists(atPath: u) {
            openShow(URL(fileURLWithPath: u))
        } else if let first = shows.first {
            openShow(first)
        } else {
            openTest()
        }
        timer = Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { [weak self] _ in self?.step() }
        RunLoop.main.add(timer!, forMode: .common)
        if !Self.syncOn { becomeMaster() }   // No-Sync: this device plays alone, as a master with no network
    }

    // MARK: shows and seats

    func refreshShows() { shows = ShowFile.scanDocuments() }

    /// Copies a folder picked with the Files app into Documents/shows (so it stays readable) and opens it.
    func importFolder(_ url: URL) {
        let ok = url.startAccessingSecurityScopedResource()
        defer { if ok { url.stopAccessingSecurityScopedResource() } }
        let fm = FileManager.default
        guard let docs = fm.urls(for: .documentDirectory, in: .userDomainMask).first else { return }
        let dest = docs.appendingPathComponent("shows").appendingPathComponent(url.lastPathComponent)
        try? fm.createDirectory(at: dest.deletingLastPathComponent(), withIntermediateDirectories: true)
        try? fm.removeItem(at: dest)
        do { try fm.copyItem(at: url, to: dest) } catch { status = "Could not copy: \(error.localizedDescription)"; return }
        refreshShows()
        if let sh = ShowFile.scanDocuments().first(where: { $0.path.hasPrefix(dest.path) }) { openShow(sh) }
    }

    private func openTest() {
        show = nil; seats = []; seatID = ""; showTitle = "Test clip"; layerInfo = ["1  test.mp4  100%"]
        guard let url = Bundle.main.url(forResource: "test", withExtension: "mp4") else { return }
        let n = ClipNode(id: "test", url: url, muted: true)
        setNodes([n]); layers = [LayerView(id: "test", player: n.player, opacity: 1)]
        shareShow()
    }

    func openShow(_ url: URL) {
        guard let sh = ShowFile.read(url) else { status = "Not a SyncPlayer show: \(url.lastPathComponent)"; return }
        UserDefaults.standard.set(url.path, forKey: "lastShow")
        ownFolder = sh.folder
        // Opened by hand while following: keep it until the master's show changes again.
        if let r = lastHeardRev { skipRev = (r, .infinity) }
        haveRev = nil
        footageWants = []; footage.stop(); pendingSwaps = []
        use(sh)
    }

    private func use(_ sh: ShowFile) {
        show = sh; showTitle = sh.title; seats = sh.seats
        var remembered = (UserDefaults.standard.dictionary(forKey: "seats") as? [String: String]) ?? [:]
        // A seat counts as chosen when it was remembered or given at launch; the first seat taken as a default
        // is not remembered, so the master may move this iPad off a seat another machine already has.
        let wasChosen = UserDefaults.standard.string(forKey: "seat") != nil || remembered[sh.id].map { id in sh.seats.contains { $0.id == id } } == true
        // Launch argument `-seat B` (devicectl ... process launch ... -seat B) wins over the remembered seat.
        let asked = UserDefaults.standard.string(forKey: "seat").flatMap { n in sh.seats.first { $0.name == n }?.id }
        let sid = asked ?? remembered[sh.id].flatMap { id in sh.seats.contains { $0.id == id } ? id : nil } ?? sh.seats[0].id
        if wasChosen { remembered[sh.id] = sid; UserDefaults.standard.set(remembered, forKey: "seats") }
        chooseSeat(sid, chosen: wasChosen)
    }

    /// `chosen`: false for the default seat taken when a show arrives (not remembered, reported as unchosen).
    func chooseSeat(_ id: String, chosen: Bool = true) {
        guard let sh = show, let seat = sh.seats.first(where: { $0.id == id }) else { return }
        seatID = id
        seatIsChosen = chosen
        if chosen {
            var remembered = (UserDefaults.standard.dictionary(forKey: "seats") as? [String: String]) ?? [:]
            remembered[sh.id] = id
            UserDefaults.standard.set(remembered, forKey: "seats")
        }
        let out = seat.outputs.first(where: { $0.id == wantScreen }) ?? seat.outputs.first
        playingScreen = out?.id ?? ""
        screenItems = seat.outputs.count > 1 ? seat.outputs.enumerated().map { ScreenItem(id: $1.id, name: "Screen \($0 + 1)") } : []
        let effLayers: [ShowFile.Layer] = (out?.layers ?? []).map { l in var m = l; if let c = clipOverride[l.id], sh.clips.contains(where: { $0.id == c }) { m.clipID = c }; return m }
        let used = effLayers.map(\.clipID)
        var ids: [String] = []
        for c in used + (seat.audioClip.map { [$0] } ?? []) where !ids.contains(c) { ids.append(c) }
        if ids.isEmpty, let c = sh.clips.first { ids = [c.id] }
        // sound: only when the seat has it on, from its audio clip (else its first clip)
        let soundID = (seat.audioOn == true) ? (seat.audioClip ?? ids.first) : nil
        var made: [ClipNode] = []
        var missing: [String] = []
        for cid in ids {
            if let u = sh.clipURL(cid) { made.append(ClipNode(id: cid, url: u, muted: cid != soundID)) }
            else { missing.append(sh.clips.first { $0.id == cid }?.path ?? cid) }
        }
        setNodes(made)
        layers = effLayers.filter(\.visible).compactMap { l in
            made.first { $0.id == l.clipID }.map { n in
                var v = LayerView(id: UUID().uuidString, player: n.player, opacity: l.opacity, cut: l.cut)
                v.node = n; v.look = l.look; v.maskInvert = l.maskInvert
                v.maskURL = l.mask.flatMap { sh.assetURL($0) }
                return v
            }
        }
        blend = out?.blend ?? ShowFile.Blend()
        let all = effLayers
        clipChoices = sh.clips.map { ScreenItem(id: $0.id, name: ($0.path as NSString).lastPathComponent) }
        layerRows = all.enumerated().reversed().map { i, l in
            let nm = l.name ?? sh.clips.first { $0.id == l.clipID }.map { ($0.path as NSString).lastPathComponent } ?? l.clipID
            return LayerRow(id: l.id, text: "\(i + 1)  \(nm)  \(Int((l.opacity * 100).rounded()))%" + (l.cut == nil ? "" : "  Slice") + (l.visible ? "" : "  (hidden)"), clipID: l.clipID)
        }
        layerInfo = all.enumerated().reversed().map { i, l in
            let nm = l.name ?? sh.clips.first { $0.id == l.clipID }.map { ($0.path as NSString).lastPathComponent } ?? l.clipID
            return "\(i + 1)  \(nm)  \(Int((l.opacity * 100).rounded()))%" + (l.cut == nil ? "" : "  Slice") + (l.visible ? "" : "  (hidden)")
        }
        if !missing.isEmpty { status = "Missing movies: " + missing.joined(separator: ", ") }
        shareShow()
    }

    /// A movie arrived or was replaced: build the seat's players again.
    /// The user picked a Screen on this device: play only it, and tell the master (the ping carries it; the later pick wins).
    func pickScreen(_ id: String) {
        wantScreen = id
        reloadSeat()
    }

    private func reloadSeat() {
        guard show != nil, !seatID.isEmpty else { return }
        chooseSeat(seatID, chosen: seatIsChosen)
    }

    /// Put replaced movies in place when it does not cut the picture: paused, or right after the loop starts.
    private func trySwaps(playing: Bool, atLoopStart: Bool) {
        guard !pendingSwaps.isEmpty, !playing || atLoopStart else { return }
        var done = false
        for p in pendingSwaps where footage.commit(p) { done = true }
        pendingSwaps = []
        if done { reloadSeat() }
    }

    // MARK: being the master

    /// Become the master: continue from the picture shown now, with a `since` newer than the master followed.
    func becomeMaster() {
        guard master == nil else { return }
        lock.lock()
        var initial: Schedule? = nil
        if f.masterAlive(now: hostNow()), f.clock.ready, var s = f.schedule {
            s.anchorHost -= f.clock.offset   // into this device's clock
            initial = s
        }
        let since = max(Date().timeIntervalSince1970, f.masterSince + 1)
        lock.unlock()
        masterClock.clips = { [weak self] in self?.nodes ?? [] }
        do {
            let m = try Master(transport: masterClock, broadcast: "255.255.255.255", extraTargets: [], initial: initial, since: since,
                               fileLabel: { [weak self] in self?.fileLabel ?? "" }, loopPolicy: { [weak self] in (true, self?.loopFixed ?? 0) },
                               networked: Self.syncOn)
            m.name = deviceName; m.ver = Self.version
            m.assign = { [:] }
            m.onDemote = { [weak self] in self?.stopMaster(status: "Another master took over") }
            footage.stop(); footageWants = []; pendingSwaps = []
            master = m
            finder?.ownName = "SyncPlayer " + String(m.id.prefix(8))
            lock.lock(); amMaster = true; lock.unlock()
            isMaster = true
            shareShow()
        } catch {
            status = "Could not become the master: \(error.localizedDescription)"
        }
    }

    /// Back to following (the others keep the last schedule until a master speaks again).
    func stopMaster(status s: String? = nil) {
        guard let m = master else { return }
        m.stop(); master = nil
        finder?.ownName = nil
        lock.lock(); amMaster = false; lock.unlock()
        isMaster = false; masterPlaying = false; masterClock.schedule = nil
        nodes.forEach { $0.idle() }
        if let s { status = s }
    }

    func togglePlay() { master?.togglePlay(); masterPlaying = master?.schedule.playing ?? false }
    func jump(by d: Double) { master?.jump(by: d) }
    func jumpToStart() { master?.jump(to: 0) }

    /// Movie names, so followers can warn when theirs differ (like the Mac's file label).
    private var fileLabel: String { nodes.map(\.id).joined(separator: ",") }

    /// Hand out the open show and its footage, as a Mac master does (docs/protocol.md "Show sharing", "Footage sharing").
    private func shareShow() {
        guard let m = master else { return }
        guard let sh = show, let raw = try? Data(contentsOf: sh.url), let d = ShowReceive.safeCopy(raw), d.count <= ShowShare.maxBytes else {
            m.setSharedShow(nil); m.setFootage([]); return
        }
        m.setSharedShow(ShowShare.Payload(ref: ShowRef(id: sh.id, rev: ShowShare.rev(of: d), size: d.count, port: Int(ShowShare.port)), data: d))
        m.setFootage(sh.clips.compactMap { sh.clipURL($0.id)?.path })
    }

    // MARK: show sharing (docs/protocol.md "Show sharing")

    /// The followed master named its show: fetch it when it is not the one open here.
    private func heardShow(_ sh: ShowRef, host: String) {
        lastHeardRev = sh.rev
        let now = hostNow()
        guard haveRev != sh.rev, !fetching, now >= nextFetch else { return }
        if let s = skipRev, s.rev == sh.rev, now < s.until { return }
        nextFetch = now + 1   // at most once a second
        fetching = true
        ShowReceive.fetch(host: host, ref: sh) { [weak self] r in
            guard let self else { return }
            self.fetching = false
            switch r {
            case .failure: self.nextFetch = hostNow() + 2   // retry after 2 s
            case .success(let data):
                let url = ShowReceive.receivedURL(id: sh.id)
                try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
                guard let safe = ShowReceive.safeCopy(data), (try? safe.write(to: url)) != nil, var file = ShowFile.read(url) else {
                    self.skipRev = (sh.rev, hostNow() + 30); self.status = "Could not open the master's show"; return
                }
                // movies by name next to the show opened here, else in Documents
                file.folder = self.ownFolder ?? FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first ?? file.folder
                let first = self.haveRev == nil
                self.haveRev = sh.rev; self.skipRev = nil
                self.footageWants = file.footageWants()
                self.use(file)
                if first { self.status = "Opened the master's show" }
            }
        }
    }

    /// The followed master's beacon: its `dv` (none: an older master, no list).
    private func heardDevices(port: Int?, host: String, mid: String) {
        devFrom = port.map { (host, $0, mid) }
        if port == nil || (devMid != nil && devMid != mid) { if !devices.isEmpty { devices = [] }; devMid = nil }
    }

    private func devicesTick(now: Double) {
        if !devices.isEmpty, now - devGotAt > 6 { devices = []; devMid = nil }
        guard listShown, !devAsking, now >= devNextAsk, let from = devFrom else { return }
        devNextAsk = now + 2
        devAsking = true
        ShowReceive.fetchDevices(host: from.host, port: from.port) { [weak self] r in
            guard let self else { return }
            self.devAsking = false
            switch r {
            case .success(let l):
                guard self.devFrom?.mid == from.mid else { return }
                self.devices = l; self.devMid = from.mid; self.devGotAt = hostNow()
            case .failure: self.devNextAsk = hostNow() + 1
            }
        }
    }

    /// One line per machine of the master's list, the master first; this iPad marked.
    var deviceLines: [String] {
        var mine = false
        return devices.map { d in
            var me = false
            if !mine, d.master != true, d.name == deviceName, d.seat == nil || d.seat == seatName { mine = true; me = true }
            let err = me ? String(format: "%+.1f ms", lastErr * 1000) : d.err.map { String(format: "%.1f ms", $0) } ?? ""
            return [d.master == true ? "♛" : (me ? "▶" : "·"), d.name, d.seat.map { "Seat \($0)" } ?? "", err, d.ver, d.warn.map { "⚠ \($0)" } ?? ""]
                .filter { !$0.isEmpty }.joined(separator: "  ")
        }
    }

    private func setNodes(_ n: [ClipNode]) {
        nodes.forEach { $0.player.pause() }
        nodes = n; loops = 0; lastCycleIndex = -1; lastErr = 0
    }

    // MARK: network and following

    static func localIPs() -> [String] {
        var out: [String] = []
        var ifa: UnsafeMutablePointer<ifaddrs>?
        guard getifaddrs(&ifa) == 0, let first = ifa else { return out }
        defer { freeifaddrs(ifa) }
        for p in sequence(first: first, next: { $0.pointee.ifa_next }) {
            guard let a = p.pointee.ifa_addr, a.pointee.sa_family == UInt8(AF_INET) else { continue }
            let name = String(cString: p.pointee.ifa_name)
            guard name.hasPrefix("en") else { continue }
            var buf = [CChar](repeating: 0, count: Int(NI_MAXHOST))
            getnameinfo(a, socklen_t(a.pointee.sa_len), &buf, socklen_t(buf.count), nil, 0, NI_NUMERICHOST)
            let ip = String(cString: buf)
            if !ip.hasPrefix("169.254") { out.append(ip) }
        }
        return out
    }

    /// Publish only when changed, so SwiftUI does not rebuild (and dismiss open menus) 20 times a second.
    private func setText(_ s: String, _ d: String) {
        if status != s { status = s }
        var d = d
        if useStage, let r = stageRenderer { d += "  GPU \(Int(r.drawRate.rounded())) fps \(layers.count)L" }
        if detail != d { detail = d }
    }

    /// iOS 16+ returns only the model ("iPad") for UIDevice.current.name. Several iPads must be told apart in the
    /// master's list, so a launch argument `-name Foo` (or the saved "deviceName") wins; else model + last IP digits.
    private lazy var deviceName: String = {
        if let n = UserDefaults.standard.string(forKey: "name"), !n.isEmpty { return String(n.prefix(40)) }
        let model = UIDevice.current.name
        if let last = Self.localIPs().first?.split(separator: ".").last { return "\(model) .\(last)" }
        return model
    }()

    private func step() {
        let now = hostNow()
        tick += 1
        let longest = nodes.map(\.duration).max() ?? 0
        if let m = master { masterStep(m, now: now, longest: longest); return }
        devicesTick(now: now)
        // No master heard: ping the masters Bonjour found, so they send their beacon here (no broadcast on iOS).
        if now >= nextHello {
            nextHello = now + 1
            lock.lock(); let alive = f.masterAlive(now: now); lock.unlock()
            if !alive, let finder = finder, let s = clockSock, !finder.addresses.isEmpty {
                var hello = Message(k: "p")
                hello.id = 0; hello.t1 = now; hello.name = deviceName; hello.ver = Self.version; hello.os = "ios"
                let data = hello.encoded()
                for a in finder.addresses { queue.async { s.send(data, to: a) } }
            }
        }
        lock.lock()
        let ping = f.pingDue(now: now, name: deviceName, ver: Self.version,
                             errMs: lastErr * 1000, dur: longest, screen: playingScreen.isEmpty ? nil : playingScreen, layerPick: Date().timeIntervalSince(lastPickAt) < 10 ? lastPickSent : nil, seat: show == nil ? nil : seatName, seatChosen: (show?.seats.count ?? 0) > 1 ? seatIsChosen : nil, tick: tick)
        let addr = masterAddr
        let alive = f.masterAlive(now: now)
        let ready = f.clock.ready, offset = f.clock.offset, rtt = f.clock.rtt, count = f.clock.count
        let sched = f.schedule
        let mname = f.masterName ?? f.masterHost
        let ident = alive && f.masterIdent
        let wantSeat = alive ? f.masterAssign[deviceName] : nil
        let wantShot = alive ? f.masterScreens[deviceName] : nil
        lock.unlock()
        // The master moved this iPad to a seat (Seat Map): switch once per new value.
        if let w = wantSeat, w != lastAssign, let st = show?.seats.first(where: { $0.name == w }) {
            lastAssign = w
            if st.id != seatID { chooseSeat(st.id) }
        }
        // The master picked a Screen for this machine: play that one only (nil / unknown id = the first Screen).
        if wantShot != lastSS {
            lastSS = wantShot
            wantScreen = wantShot
            if show != nil, !seatID.isEmpty { reloadSeat() }
        }
        let sig = "\(deviceName)|\(show == nil ? "" : seatName)|\(seatIsChosen)|\(show?.seats.count ?? 0)"
        if Self.syncOn, sig != advertSig {
            advertSig = sig
            advert.update(name: deviceName, os: "ios", ver: Self.version, seat: (show?.seats.count ?? 0) > 1 ? seatName : nil,
                          sc: (show?.seats.count ?? 0) > 1 ? seatIsChosen : nil, screens: 1)
        }
        let card = ident ? "\(UIDevice.current.name)\n\(myIPs)" + (show == nil ? "" : "\nSeat \(seatName)") : nil
        if identText != card { identText = card }
        if let ping, let addr, let s = clockSock { queue.async { s.send(ping.encoded(), to: addr) } }

        // Same as Mac / Windows / Pi: when the master goes quiet, carry on alone with the last schedule
        // (once the clock was learned and there is something to play).
        guard alive || (ready && sched != nil && longest > 0) else {
            setText("Waiting for a master…", "Looking for one on this network. Or press Master to be the master.   IP: \(myIPs)")
            nodes.forEach { $0.idle() }
            return
        }
        if ready, sched != nil, longest <= 0 {
            // The clock is fine; this iPhone/iPad just has no movie to play yet.
            setText("Waiting for the movies from \(mname)…", footageStatus ?? (show == nil ? "No show received yet." : "Receiving or missing movies."))
            return
        }
        guard ready, let s = sched, longest > 0 else {
            setText("Learning the clock from \(mname)…", "samples \(count)"); return
        }
        let off = { [weak self] () -> Double in
            guard let self else { return 0 }
            self.lock.lock(); defer { self.lock.unlock() }
            return self.f.clock.offset
        }
        for n in nodes { n.follow(s, offset: off, now: now) }
        // worst error among the clips
        lastErr = nodes.map(\.lastErr).max { abs($0) < abs($1) } ?? 0
        let span = (s.cycle ?? 0) > 0 ? s.cycle! : longest
        let idx = Int(s.timeline(local: now, offset: offset) / span)
        let wrapped = lastCycleIndex >= 0 && idx > lastCycleIndex
        if wrapped { loops += 1 }
        lastCycleIndex = idx
        trySwaps(playing: s.playing, atLoopStart: wrapped)
        let resyncs = nodes.map(\.resyncs).reduce(0, +)
        let st = alive ? (s.playing ? "Following " : "Paused by ") + mname + (show == nil ? "" : " — seat \(seatName)")
                       : (s.playing ? "Playing — master not seen (continuing alone) — " : "Stopped — master not seen — ") + mname
        let dt = String(format: "offset %.3f ms  rtt %.1f ms  err %+.2f ms  resyncs %d  loops %d  clips %d  epoch %d",
                        offset * 1000, rtt * 1000, lastErr * 1000, resyncs, loops, nodes.count, s.epoch)
        setText(st, footageStatus.map { dt + "\n" + $0 } ?? dt)
        writeLog(now: now, offset: offset, rtt: rtt, s: s, resyncs: resyncs)
    }

    private var lastDevices = 0.0

    /// This device is the master: play by its own schedule (offset 0) and list the followers.
    private func masterStep(_ m: Master, now: Double, longest: Double) {
        let s = m.schedule
        if masterPlaying != s.playing { masterPlaying = s.playing }
        if identText != nil { identText = nil }
        if longest > 0 { for n in nodes { n.follow(s, offset: { 0 }, now: now) } }
        lastErr = 0
        if now - lastDevices >= 1 {
            lastDevices = now
            let own = DeviceInfo(name: deviceName, os: "ios", seat: show == nil ? nil : seatName, ver: Self.version, master: true)
            m.setDevices(own: own)
            let list = [own] + m.peers.map { DeviceInfo(name: $0.name, os: $0.os, seat: $0.seat, ver: $0.ver, err: $0.err, warn: $0.warn) }
            if devices != list { devices = list }
        }
        let pos = m.position(), loop = (s.cycle ?? 0) > 0 ? s.cycle! : longest
        let shown = loop > 0 ? pos.truncatingRemainder(dividingBy: loop) : pos
        setText((s.playing ? "Master — playing" : "Master — paused") + (show == nil ? "" : " — seat \(seatName)") + "  followers \(m.peers.count)",
                String(format: "position %.1f s  loop %.1f s  epoch %d   IP: %@", shown, loop, s.epoch, myIPs))
    }

    // MARK: log

    /// Documents/follow-log.csv, one line per second (new file per launch). Read it from a Mac:
    /// xcrun devicectl device copy from --device <id> --domain-type appDataContainer
    ///   --domain-identifier com.nakayasu.syncfollower --source Documents/follow-log.csv --destination <path>
    private func openLog() {
        guard let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first else { return }
        let url = dir.appendingPathComponent("follow-log.csv")
        let head = "wall,host,offset_ms,rtt_ms,err_ms,max_abs_err_ms,resyncs,loops,epoch,playing,seat,clips,ident\n"
        try? head.write(to: url, atomically: true, encoding: .utf8)
        logHandle = try? FileHandle(forWritingTo: url)
        _ = logHandle?.seekToEndOfFile()
    }

    private func writeLog(now: Double, offset: Double, rtt: Double, s: Schedule, resyncs: Int) {
        maxAbsErr = max(maxAbsErr, abs(lastErr))
        guard now - lastLog >= 1.0 else { return }
        lastLog = now
        let line = String(format: "%@,%.3f,%.3f,%.2f,%.3f,%.3f,%d,%d,%d,%d,%@,%d,%d\n",
                          ISO8601DateFormatter().string(from: Date()), now, offset * 1000, rtt * 1000,
                          lastErr * 1000, maxAbsErr * 1000, resyncs, loops, s.epoch, s.playing ? 1 : 0,
                          seatName, nodes.count, identText == nil ? 0 : 1)
        if let d = line.data(using: .utf8) { logHandle?.write(d) }
        maxAbsErr = 0
    }
}
