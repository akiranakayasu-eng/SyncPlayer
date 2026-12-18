import Foundation

/// What a node does with the cue commands that came due (docs/design/cue-runtime.md). Pure: it only keeps
/// the list of running cue layers and says what to do to the Screen's layers; the app (Renderer side) does it.
/// A cue layer is named "cue:<Cue ID>", is never written to the .syncshow, and is removed when its cue stops.
enum CueAction: Equatable {
    /// Add (or replace) the layer "cue:<cue>" showing `clip` from `fromS` (media seconds at `now`, already moved on by the lateness).
    case start(cue: String, clip: String, fromS: Double, outS: Double?, speed: Double, opacity: Double, audio: Bool)
    case stop(cue: String)
    /// Fade `from` out and `to` in over `durS`; `to` was started by its own start command.
    case fade(from: String, to: String, durS: Double)
    case setOpacity(cue: String, value: Double)
    case pauseAll
    case resumeAll
    /// "stop" removes every cue layer, "pause" pauses them, "black" hides them (opacity 0) and keeps them.
    case panic(String)
}

struct CueRuntime {
    private(set) var running: [String] = []   // cue ids with a layer, in the order they started

    /// Turns one due command into actions. A command with a `c` or a missing field this version cannot use gives no action.
    mutating func actions(for due: CueQueue.Due) -> [CueAction] {
        let c = due.cmd
        switch c.c {
        case "start":
            guard let cue = c.cue, let clip = c.clip else { return [] }
            let sp = c.sp ?? 1
            let from = (c.inS ?? 0) + due.lateS * sp
            if let out = c.out, from >= out { return [] }   // it would already be over
            if !running.contains(cue) { running.append(cue) }
            return [.start(cue: cue, clip: clip, fromS: from, outS: c.out, speed: sp, opacity: 1, audio: c.au ?? false)]
        case "stop":
            guard let cue = c.cue, running.contains(cue) else { return [] }
            running.removeAll { $0 == cue }
            return [.stop(cue: cue)]
        case "fade":
            guard let from = c.cue, let to = c.to, let dur = c.dur else { return [] }
            return [.fade(from: from, to: to, durS: max(0, dur - due.lateS))]
        case "opacity":
            guard let cue = c.cue, let v = c.v else { return [] }
            return [.setOpacity(cue: cue, value: min(1, max(0, v)))]
        case "pause": return [.pauseAll]
        case "resume": return [.resumeAll]
        case "panic":
            let pa = c.pa ?? "stop"
            if pa == "stop" { running.removeAll() }
            return [.panic(pa)]
        default: return []
        }
    }

    /// The renderer says a layer has ended on its own (its clip reached `out`).
    mutating func ended(cue: String) { running.removeAll { $0 == cue } }
}
