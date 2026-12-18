import Foundation
import CoreMedia

/// Ports. Beacon: master -> everyone (broadcast). Clock: follower <-> master (unicast).
enum Ports {
    static let beacon: UInt16 = 47800
    static let clock: UInt16 = 47801
}

/// Seconds on this Mac's host clock (the same clock AVPlayer's atHostTime uses).
func hostNow() -> Double {
    CMClockGetTime(CMClockGetHostTimeClock()).seconds
}

/// The show state the master announces.
/// Media position at master time m (while playing) = anchorMedia + (m - anchorHost), wrapped by
/// cycle (the common loop) or, when cycle is nil, by each clip's own length.
struct Schedule: Codable, Equatable {
    var epoch: Int          // bumps on every play / pause / jump
    var playing: Bool
    var anchorHost: Double  // master host seconds
    var anchorMedia: Double // media seconds at anchorHost
    /// Common loop length (s): every clip on every Mac restarts together each cycle; a shorter
    /// clip holds its last frame until then. nil: each clip loops by its own length (v0.2).
    var cycle: Double? = nil
}

/// Beacon: the show the master hands to followers (docs/protocol.md "Show sharing", 2026-12-01).
/// rev = first 16 hex chars of the SHA-256 of the served bytes.
struct ShowRef: Codable, Equatable {
    var id: String
    var rev: String
    var size: Int
    var port: Int
}

/// One machine in the list the master hands to followers (docs/protocol.md "Device list"): the master
/// first (master = true), then every follower it heard in the last 3 s.
struct DeviceInfo: Codable, Equatable {
    var name: String
    var os: String? = nil     // "mac", "win", "ios", "linux"
    var seat: String? = nil
    var ver: String
    var err: Double? = nil    // ms, the follower's own offset; nil for the master
    var warn: String? = nil
    var master: Bool? = nil   // true on the master's row only
}

struct DeviceList: Codable {
    var v = 1
    var devices: [DeviceInfo]
}

struct Message: Codable {
    var k: String           // "b" beacon, "p" ping, "q" pong, "h" presence (a follower says it is here, broadcast every 2 s)
    var s: Schedule? = nil
    var id: Int? = nil
    var t1: Double? = nil   // follower send time (follower clock)
    var t2: Double? = nil   // master receive time (master clock)
    var t3: Double? = nil   // master send time (master clock)
    var mid: String? = nil  // master id (beacon)
    var since: Double? = nil // when this master took over (wall clock); the newest master wins
    var file: String? = nil // movie file name the master plays (beacon)
    var dur: Double? = nil  // longest clip of the follower (ping), for the common loop length
    var ident: Bool? = nil  // beacon: every Mac shows its name and screen numbers (N on the master)
    var name: String? = nil // beacon / ping: the sending Mac's name
    var ver: String? = nil  // beacon / ping: the app version ("0.3.3 (abc1234)")
    var err: Double? = nil  // ping: the follower's current offset (ms)
    var warn: String? = nil // ping: the follower's first problem in a few words
    var seat: String? = nil // ping: the seat the follower is (its name), when the show has several
    var os: String? = nil   // ping: the follower's kind of machine: "mac", "win", "ios", "linux" (Seat Map)
    var sh: ShowRef? = nil  // beacon: the master's show, fetched with GET /show on sh.port (docs/protocol.md "Show sharing")

    var sc: Bool? = nil     // ping: the follower's seat was chosen (remembered or given), false = it is the default; the master moves unchosen ones off a seat that is already taken (2026-12-04)
    var se: [String]? = nil // beacon: [seat name, screen id, selected layer id (optional)] the master is editing while it looks at another seat; the machine of that seat selects that screen too (2026-12-05)
    var sa: [String: String]? = nil // beacon: the master moves machines to seats (machine name → seat name); a machine named here switches to that seat (Seat Map, 2026-12-04)

    var screens: Int? = nil // ping: how many screens the machine plays; 1 = a one-screen device (Pi box, iOS), which plays only the screen the master picks (2026-12-05)
    var mv: [String]? = nil // ping: [machine name, seat name] a follower asks the master to move that machine to that seat (Seat Map on a follower; sent ~10 s, taken once per change, 2026-12-06)
    var rq: [String]? = nil // ping: [nonce, op, seat name, argument] a follower asks the master to change the show's seats: op add / dup / ren (argument = new name) / del; sent ~10 s, taken once per nonce (2026-12-06)
    var scr: String? = nil  // ping: the screen id a one-screen machine plays now; when it changes (the user picked on the device) the master takes it as the pick (the later pick wins, 2026-12-05)
    var lk: [String]? = nil // ping: [layer id, clip id] the user picked on a one-screen device; the master gives that layer the clip when it CHANGES (the later pick wins, 2026-12-05)
    var ss: [String: String]? = nil // beacon: the screen a one-screen machine plays (machine name → screen id); not named or not found = the seat's first screen (2026-12-05)

    var dv: Int? = nil      // beacon: the TCP port that answers GET /devices (docs/protocol.md "Device list")

    var seq: Int? = nil     // cq (timed cue command, docs/protocol.md "Cue commands", 2026-12-16): per-master increasing number; repeats carry the same one
    var cmd: CueCmd? = nil  // cq: the command
    var cs: Int? = nil      // beacon: the highest cq seq the master has sent
    var v: [String: Double]? = nil // lv (live values, docs/design/live-values.md, 2026-12-18): target name -> value; seq orders them
    var t: Double? = nil    // lv: the sender's time of making it (master clock)

    func encoded() -> Data { (try? JSONEncoder().encode(self)) ?? Data() }
    static func decode(_ d: Data) -> Message? { try? JSONDecoder().decode(Message.self, from: d) }
}
