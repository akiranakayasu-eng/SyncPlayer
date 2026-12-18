import Foundation

/// The cue layers of this node (docs/design/cue-runtime.md): what is playing, where, how loud (opacity), fading.
/// Pure: it never reads the clock or opens a movie. `apply` turns a `CueAction` into `Effect`s that the app carries
/// out on its players; `opacity` and `finished` are asked every frame. Mac only (iOS has no Screens).
struct CueLayers {
    enum Effect: Equatable {
        case open(id: String, clip: String, fromS: Double)
        case close(id: String)
        /// Hold the picture of this cue still at this media position.
        case hold(id: String, atS: Double)
        /// Play this cue again from this media position, now.
        case play(id: String, fromS: Double)
    }

    struct Fade: Equatable {
        var out: Bool
        var start: Double
        var dur: Double
    }

    struct Item: Equatable {
        var clip: String
        var fromS: Double
        var outS: Double?
        var startHost: Double
        var base: Double
        var pausedAt: Double?
        var fade: Fade?
    }

    private(set) var items: [String: Item] = [:]
    /// Cue ids, oldest first (the newest is drawn in front).
    private(set) var order: [String] = []
    /// A "black" panic: every cue layer is drawn with opacity 0 until the next start or resume.
    private(set) var blackout = false

    /// Media position of a cue at host time `now` (one-speed playback; a different `sp` is not supported yet).
    func position(of id: String, now: Double) -> Double? {
        guard let i = items[id] else { return nil }
        return i.fromS + ((i.pausedAt ?? now) - i.startHost)
    }

    mutating func remove(_ id: String) {
        items[id] = nil
        order.removeAll { $0 == id }
    }

    mutating func apply(_ a: CueAction, now: Double) -> [Effect] {
        switch a {
        case .start(let cue, let clip, let fromS, let outS, _, let opacity, _):
            var fx: [Effect] = []
            if items[cue] != nil { fx.append(.close(id: cue)); order.removeAll { $0 == cue } }
            items[cue] = Item(clip: clip, fromS: fromS, outS: outS, startHost: now, base: opacity, pausedAt: nil, fade: nil)
            order.append(cue)
            blackout = false
            fx.append(.open(id: cue, clip: clip, fromS: fromS))
            return fx
        case .stop(let cue):
            guard items[cue] != nil else { return [] }
            remove(cue)
            return [.close(id: cue)]
        case .fade(let from, let to, let durS):
            if items[from] != nil { items[from]?.fade = Fade(out: true, start: now, dur: durS) }
            if items[to] != nil { items[to]?.fade = Fade(out: false, start: now, dur: durS) }
            return []
        case .setOpacity(let cue, let value):
            items[cue]?.base = value
            return []
        case .pauseAll:
            return pauseAll(now: now)
        case .resumeAll:
            blackout = false
            return resumeAll(now: now)
        case .panic(let how):
            switch how {
            case "pause": return pauseAll(now: now)
            case "black": blackout = true; return []
            default:
                let ids = order
                items.removeAll(); order.removeAll()
                return ids.map { .close(id: $0) }
            }
        }
    }

    private mutating func pauseAll(now: Double) -> [Effect] {
        var fx: [Effect] = []
        for id in order where items[id]?.pausedAt == nil {
            items[id]?.pausedAt = now
            if let p = position(of: id, now: now) { fx.append(.hold(id: id, atS: p)) }
        }
        return fx
    }

    private mutating func resumeAll(now: Double) -> [Effect] {
        var fx: [Effect] = []
        for id in order {
            guard let i = items[id], let at = i.pausedAt else { continue }
            items[id]?.startHost += now - at
            items[id]?.pausedAt = nil
            if let p = position(of: id, now: now) { fx.append(.play(id: id, fromS: p)) }
        }
        return fx
    }

    /// The opacity to draw a cue layer with: the live value if there is one, else its own, times the fade, times the blackout.
    func opacity(of id: String, now: Double, live: Double?) -> Double {
        guard let i = items[id], !blackout else { return 0 }
        var o = live ?? i.base
        if let f = i.fade {
            let p = f.dur > 0 ? min(1, max(0, (now - f.start) / f.dur)) : 1
            o *= f.out ? 1 - p : p
        }
        return o
    }

    /// Cues that are over: their clip reached `out` (or its own end, `durationOf`), or a fade-out has finished.
    func finished(now: Double, durationOf: (String) -> Double?) -> [String] {
        order.filter { id in
            guard let i = items[id] else { return false }
            if let f = i.fade, f.out, now - f.start >= f.dur { return true }
            guard i.pausedAt == nil, let pos = position(of: id, now: now) else { return false }
            if let end = i.outS ?? durationOf(id), end > 0, pos >= end { return true }
            return false
        }
    }
}
