import XCTest
@testable import SyncPlayer

/// docs/design/live-vectors.json: live values (`k:"lv"`, docs/design/live-values.md).
/// The same file is run by cross/proto/tests/live_vectors.rs.
final class LiveVectorTests: XCTestCase {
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
            .appendingPathComponent("../../docs/design/live-vectors.json").standardized
        return try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any])
    }

    func testLimitsMatchTheVectors() throws {
        let l = try XCTUnwrap(try vectors()["limits"] as? [String: Any])
        XCTAssertEqual(l["stale_s"] as? Double, LiveValues.staleS)
        XCTAssertEqual(l["ttl_s"] as? Double, LiveValues.ttlS)
        XCTAssertEqual(l["return_s"] as? Double, LiveValues.returnS)
        XCTAssertEqual(l["max_targets"] as? Int, LiveValues.maxTargets)
    }

    func testCodec() throws {
        let cases = try XCTUnwrap(try vectors()["codec"] as? [[String: Any]])
        XCTAssertGreaterThanOrEqual(cases.count, 4)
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

    func testCases() throws {
        let cases = try XCTUnwrap(try vectors()["cases"] as? [[String: Any]])
        XCTAssertGreaterThanOrEqual(cases.count, 13)
        for c in cases {
            let name = try XCTUnwrap(c["name"] as? String)
            let offset = try XCTUnwrap(c["offset"] as? Double)
            var l = LiveValues()
            for (i, st) in try XCTUnwrap(c["steps"] as? [[String: Any]]).enumerated() {
                let at = "\(name) step \(i)"
                switch try XCTUnwrap(st["op"] as? String) {
                case "offer":
                    let v = try XCTUnwrap(st["v"] as? [String: Double])
                    let r = l.offer(seq: try XCTUnwrap(st["seq"] as? Int), t: try XCTUnwrap(st["t"] as? Double), values: v,
                                    now: try XCTUnwrap(st["now"] as? Double), offset: offset)
                    let word: String
                    switch r { case nil: word = "ok"; case .old?: word = "old"; case .stale?: word = "stale"; case .tooMany?: word = "too_many" }
                    XCTAssertEqual(word, st["expect"] as? String, at)
                case "value":
                    let got = l.value(for: try XCTUnwrap(st["target"] as? String), now: try XCTUnwrap(st["now"] as? Double),
                                      base: try XCTUnwrap(st["base"] as? Double))
                    if let want = st["expect"] as? Double {
                        XCTAssertEqual(try XCTUnwrap(got, "\(at): want a value"), want, accuracy: 1e-9, at)
                    } else {
                        XCTAssertNil(got, at)
                    }
                case "forget": l.forget(try XCTUnwrap(st["target"] as? String))
                case "clear": l.clear()
                default: XCTFail("\(at): unknown op")
                }
            }
        }
    }
}
