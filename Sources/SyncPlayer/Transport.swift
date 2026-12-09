import Foundation

/// All clips of the show on one timeline. One SyncNode per clip, all following the same
/// schedule and clock offset. The timeline is not wrapped: each clip wraps it by the common loop
/// length (schedule.cycle) or, without one, by its own length.
final class Transport {
    private(set) var nodes: [String: SyncNode] = [:]
    private(set) var frames: [String: FrameSource] = [:]
    private var paths: [String: String] = [:]
    private(set) var order: [String] = []
    /// Clips opened only to be looked at (the Preview of another seat's screens): they follow the clock like the
    /// others but are not in `order` and not counted in the errors below.
    private var extra: Set<String> = []
    private var counted: [SyncNode] { nodes.filter { !extra.contains($0.key) }.map(\.value) }

    var schedule: Schedule? {
        didSet { for n in nodes.values { n.schedule = schedule } }
    }
    /// master clock - local clock, nil while unknown. Every node asks this.
    var clockOffset: () -> Double? = { 0 }

    /// Make the nodes match the clips. Unchanged clips keep playing.
    func setClips(_ clips: [Clip], also looked: [Clip] = []) {
        let all = clips + looked.filter { l in !clips.contains { $0.id == l.id } }
        extra = Set(all.map(\.id)).subtracting(clips.map(\.id))
        let want = Dictionary(all.map { ($0.id, $0.path) }, uniquingKeysWith: { a, _ in a })
        for (id, n) in nodes where want[id] != paths[id] {
            n.stop()
            nodes[id] = nil; frames[id] = nil; paths[id] = nil
        }
        for c in all where nodes[c.id] == nil {
            let n = SyncNode(url: URL(fileURLWithPath: c.path), muted: true)
            n.clockOffset = { [weak self] in self?.clockOffset() }
            n.schedule = schedule
            nodes[c.id] = n
            frames[c.id] = FrameSource(node: n)
            paths[c.id] = c.path
        }
        order = clips.map(\.id)
    }

    /// Drop the nodes that play these files, so the next setClips opens them again (a file that was missing or replaced).
    func reload(paths wanted: Set<String>) {
        for (id, n) in nodes where wanted.contains(self.paths[id] ?? "") {
            n.stop()
            nodes[id] = nil; frames[id] = nil; self.paths[id] = nil
        }
    }

    var orderedNodes: [(id: String, node: SyncNode)] { order.compactMap { id in nodes[id].map { (id, $0) } } }

    /// The longest clip: its length is the length shown, and the one jumps are measured by.
    var primary: SyncNode? { orderedNodes.map(\.node).max { $0.duration < $1.duration } }
    /// Length of this Mac's longest clip.
    var longest: Double { primary?.duration ?? 0 }
    /// Length of one loop: the common loop length from the master, else the longest clip.
    var duration: Double {
        if let c = schedule?.cycle, c > 0 { return c }
        return longest
    }
    var ready: Bool { nodes.values.contains { $0.ready } }

    func tick() { for n in nodes.values { n.tick() } }

    /// Timeline position (not wrapped) at a local host time.
    func timeline(atLocal h: Double) -> Double? {
        guard let s = schedule, let off = clockOffset() else { return nil }
        if !s.playing { return s.anchorMedia }
        return s.anchorMedia + max(0, h + off - s.anchorHost)
    }

    /// Position to show, wrapped by the longest clip.
    func displayTime() -> Double {
        guard let t = timeline(atLocal: hostNow()) else { return 0 }
        let d = duration
        return d > 0 ? t.truncatingRemainder(dividingBy: d) : t
    }

    /// Where the pictures are now (for a new master that has no schedule yet).
    func currentPosition() -> Double {
        guard let p = primary, p.ready else { return 0 }
        let t = p.position
        return t.isFinite ? t : 0
    }

    func setAudio(clipID: String?, on: Bool, volume: Double = 1, deviceUID: String? = nil) {
        for (id, n) in nodes {
            n.setMuted(!(on && id == clipID))
            if on && id == clipID { n.setOutput(volume: volume, deviceUID: deviceUID) }
        }
    }

    /// Several sounds at once: each listed movie plays with its own volume and output (when `on` and not muted); the rest are silent.
    func setSounds(_ list: [SeatSound], on: Bool) {
        for (id, n) in nodes {
            if on, let s = list.first(where: { $0.clip == id }), s.muted != true {
                n.setMuted(false)
                n.setOutput(volume: s.level, volumeR: s.volumeR, deviceUID: AudioDevices.resolve(s.device))
            } else {
                n.setMuted(true)
            }
        }
    }

    func stopAll() {
        for n in nodes.values { n.stop() }
    }

    /// Largest current error among the clips that are playing (s).
    var maxError: Double {
        counted.filter(\.ready).map(\.lastError).max { abs($0) < abs($1) } ?? 0
    }
    var resyncCount: Int { counted.map(\.resyncCount).reduce(0, +) }
    /// Loop starts over all clips that used the early-read player, and ones that did not (check 71 L1).
    var warmStarts: Int { counted.map(\.warmStarts).reduce(0, +) }
    var coldStarts: Int { counted.map(\.coldStarts).reduce(0, +) }
    /// Counters (jumps, loops, dropped frames) back to 0; nothing about playback changes.
    func resetCounts() {
        nodes.values.forEach { $0.resetCounts() }
        frames.values.forEach { $0.resetCounts() }
    }
}

extension Transport: MasterClock {}
