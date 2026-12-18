import Foundation

/// Live values (`k:"lv"`, docs/design/live-values.md, 2026-12-18): the latest value of a few targets, sent often and
/// never repeated. Pure: never reads the clock. Same rules as cross/proto/src/live_values.rs; shared test data
/// docs/design/live-vectors.json. Make a new one (or `clear()`) when the followed master changes.
struct LiveValues {
    static let staleS = 0.25     // a value made longer ago than this is dropped
    static let ttlS = 0.5        // without an update for this long a value has expired
    static let returnS = 0.5     // and eases back to its base over this long
    static let maxTargets = 16   // a message with more is dropped whole

    enum Refused { case old, stale, tooMany }

    private var lastSeq: Int?
    private var targets: [String: (value: Double, at: Double)] = [:]

    /// `cue:<Cue ID>.opacity` with a non-empty id.
    static func isKnownTarget(_ name: String) -> Bool {
        guard name.hasPrefix("cue:"), name.hasSuffix(".opacity"), name.count > "cue:.opacity".count else { return false }
        return true
    }

    mutating func clear() { lastSeq = nil; targets.removeAll() }
    mutating func forget(_ target: String) { targets[target] = nil }
    var count: Int { targets.count }

    /// A message arrived at local time `now`; `t` = the sender's time of making it; `offset` = master clock - local clock.
    /// The caller has already checked `mid`. nil = accepted.
    mutating func offer(seq: Int, t: Double, values: [String: Double], now: Double, offset: Double) -> Refused? {
        if let l = lastSeq, seq <= l { return .old }
        if now - (t - offset) > LiveValues.staleS { return .stale }
        if values.count > LiveValues.maxTargets { return .tooMany }
        lastSeq = seq
        for (name, v) in values where LiveValues.isKnownTarget(name) && v.isFinite {
            targets[name] = (min(1, max(0, v)), now)
        }
        return nil
    }

    /// What to draw `target` with at local time `now`, given its `base` (what the cue itself set); nil = no live value, draw the base.
    func value(for target: String, now: Double, base: Double) -> Double? {
        guard let (v, at) = targets[target] else { return nil }
        let idle = now - at - LiveValues.ttlS
        if idle <= 0 { return v }
        if idle >= LiveValues.returnS { return nil }
        return v + (base - v) * (idle / LiveValues.returnS)
    }
}
