import Foundation

/// The command inside a `cq` message (docs/protocol.md "Cue commands", 2026-12-16). `c` is one of start, stop,
/// fade, pause, resume, panic, opacity; a `c` this version does not know is read and queued like any other.
/// Same rules as cross/proto/src/cue_msg.rs; shared test data docs/design/cue-vectors.json.
struct CueCmd: Codable, Equatable {
    var c: String
    var at: Double? = nil   // master host seconds to run it at; nil = now
    var cue: String? = nil
    var clip: String? = nil
    var inS: Double? = nil  // JSON key "in"
    var out: Double? = nil
    var sp: Double? = nil
    var to: String? = nil   // fade: the cue it fades to (cue is the one it fades from)
    var dur: Double? = nil
    var v: Double? = nil    // opacity 0-1
    var pa: String? = nil   // panic: "stop" / "pause" / "black"
    var au: Bool? = nil     // start: play the clip's sound too (nil = silent)
    var tg: [String]? = nil // seats it is for; nil = every node

    enum CodingKeys: String, CodingKey {
        case c, at, cue, clip, inS = "in", out, sp, to, dur, v, pa, au, tg
    }
}

/// The node's queue of timed cue commands. Pure: never reads the clock. Make a new one (or `clear()`) when the
/// followed master changes.
struct CueQueue {
    static let maxLeadS = 30.0   // refuse a command further ahead than this
    static let maxLateS = 2.0    // refuse a command that arrives later than this
    static let maxPending = 256
    static let seenKeep = 128

    enum Refused { case duplicate, notForMe, tooFar, tooLate, full }

    struct Due: Equatable {
        var seq: Int
        var cmd: CueCmd
        /// Seconds past its time it is taken (0 when on time); a start seeks ahead by this much.
        var lateS: Double
    }

    private struct Pending { var seq: Int; var due: Double; var cmd: CueCmd }
    private var seen: [Int] = []
    private var pending: [Pending] = []

    var pendingCount: Int { pending.count }

    mutating func clear() { seen.removeAll(); pending.removeAll() }

    /// A cq message arrived at local time `now`; `offset` = master clock - local clock. nil = queued.
    mutating func offer(seq: Int, cmd: CueCmd, now: Double, offset: Double, mySeat: String?) -> Refused? {
        if seen.contains(seq) { return .duplicate }
        if let tg = cmd.tg {
            guard let s = mySeat, tg.contains(s) else { return .notForMe }
        }
        let due = cmd.at.map { $0 - offset } ?? now
        let lead = due - now
        if lead > CueQueue.maxLeadS { return .tooFar }
        if lead < -CueQueue.maxLateS { return .tooLate }
        if pending.count >= CueQueue.maxPending { return .full }
        seen.append(seq)
        if seen.count > CueQueue.seenKeep { seen.removeFirst(seen.count - CueQueue.seenKeep) }
        pending.append(Pending(seq: seq, due: due, cmd: cmd))
        return nil
    }

    /// Commands whose time has come at local time `now`, in order of time, then seq.
    mutating func takeDue(now: Double) -> [Due] {
        let ready = pending.filter { $0.due <= now }
        pending.removeAll { $0.due <= now }
        return ready.sorted { $0.due != $1.due ? $0.due < $1.due : $0.seq < $1.seq }
            .map { Due(seq: $0.seq, cmd: $0.cmd, lateS: max(0, now - $0.due)) }
    }
}
