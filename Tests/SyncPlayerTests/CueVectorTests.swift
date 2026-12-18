import XCTest
@testable import SyncPlayer

/// docs/design/cue-vectors.json: timed cue commands `cq` (docs/protocol.md "Cue commands").
/// The same file is run by cross/proto/tests/cue_vectors.rs.
final class CueVectorTests: XCTestCase {
    /// JSON equality where 1 and 1.0 are the same number, but a boolean is not a number.
    private func same(_ a: Any, _ b: Any) -> Bool {
        if let x = a as? [String: Any], let y = b as? [String: Any] {
            return x.count == y.count && x.allSatisfy { k, p in y[k].map { same(p, $0) } ?? false }
        }
        if let x = a as? [Any], let y = b as? [Any] { return x.count == y.count && zip(x, y).allSatisfy { same($0, $1) } }
        if let x = a as? NSNumber, let y = b as? NSNumber {
            let xb = CFGetTypeID(x) == CFBooleanGetTypeID(), yb = CFGetTypeID(y) == CFBooleanGetTypeID()
            return xb == yb && x.doubleValue == y.doubleValue
        }
        if let x = a as? String, let y = b as? String { return x == y }
        return false
    }

    private func vectors() throws -> [String: Any] {
        let file = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .appendingPathComponent("../../docs/design/cue-vectors.json").standardized
        return try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any])
    }

    func testLimitsMatchTheVectors() throws {
        let l = try XCTUnwrap(try vectors()["limits"] as? [String: Any])
        XCTAssertEqual(l["max_lead_s"] as? Double, CueQueue.maxLeadS)
        XCTAssertEqual(l["max_late_s"] as? Double, CueQueue.maxLateS)
        XCTAssertEqual(l["max_pending"] as? Int, CueQueue.maxPending)
        XCTAssertEqual(l["seen_keep"] as? Int, CueQueue.seenKeep)
    }

    func testCodec() throws {
        let cases = try XCTUnwrap(try vectors()["codec"] as? [[String: Any]])
        XCTAssertGreaterThanOrEqual(cases.count, 10)
        for c in cases {
            let name = try XCTUnwrap(c["name"] as? String)
            let text = try XCTUnwrap(c["text"] as? String)
            let expect = try XCTUnwrap(c["expect"] as? [String: Any])
            let got = Message.decode(Data(text.utf8))
            if expect["ok"] as? Bool == true {
                let m = try XCTUnwrap(got, "\(name): should be readable")
                let back = try JSONSerialization.jsonObject(with: m.encoded())
                XCTAssertTrue(same(back, try XCTUnwrap(expect["json"])), "\(name): got \(back), want \(String(describing: expect["json"]))")
            } else {
                XCTAssertNil(got, "\(name): should be unreadable")
            }
        }
    }

    private func word(_ r: CueQueue.Refused?) -> String {
        switch r {
        case nil: return "ok"
        case .duplicate?: return "duplicate"
        case .notForMe?: return "not_for_me"
        case .tooFar?: return "too_far"
        case .tooLate?: return "too_late"
        case .full?: return "full"
        }
    }

    func testSchedule() throws {
        let cases = try XCTUnwrap(try vectors()["sched"] as? [[String: Any]])
        XCTAssertGreaterThanOrEqual(cases.count, 16)
        for c in cases {
            let name = try XCTUnwrap(c["name"] as? String)
            let seat = c["seat"] as? String
            let offset = try XCTUnwrap(c["offset"] as? Double)
            var q = CueQueue()
            for (i, st) in try XCTUnwrap(c["steps"] as? [[String: Any]]).enumerated() {
                let at = "\(name) step \(i)"
                switch try XCTUnwrap(st["op"] as? String) {
                case "offer":
                    let data = try JSONSerialization.data(withJSONObject: try XCTUnwrap(st["cmd"]))
                    let cmd = try JSONDecoder().decode(CueCmd.self, from: data)
                    let got = word(q.offer(seq: try XCTUnwrap(st["seq"] as? Int), cmd: cmd,
                                           now: try XCTUnwrap(st["now"] as? Double), offset: offset, mySeat: seat))
                    XCTAssertEqual(got, st["expect"] as? String, at)
                case "take":
                    let got = q.takeDue(now: try XCTUnwrap(st["now"] as? Double))
                    let want = try XCTUnwrap(st["expect"] as? [[String: Any]])
                    XCTAssertEqual(got.count, want.count, "\(at): count")
                    for (g, w) in zip(got, want) {
                        XCTAssertEqual(g.seq, w["seq"] as? Int, "\(at): seq")
                        XCTAssertEqual(g.lateS, try XCTUnwrap(w["late_s"] as? Double), accuracy: 1e-9, "\(at): lateS")
                    }
                case "clear":
                    q.clear()
                default:
                    XCTFail("\(at): unknown op")
                }
            }
        }
    }
}
