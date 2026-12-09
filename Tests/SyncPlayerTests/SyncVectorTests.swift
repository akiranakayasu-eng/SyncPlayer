import XCTest
@testable import SyncPlayer

/// docs/design/sync-vectors.json: the shared test data of the sync computation (docs/core/core-spec.md section 3).
/// The same file is run by cross/proto/tests/sync_vectors.rs and box/test_sync_vectors.py.
final class SyncVectorTests: XCTestCase {
    private func vectors() throws -> [String: Any] {
        let file = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .appendingPathComponent("../../docs/design/sync-vectors.json").standardized
        return try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any])
    }

    private func num(_ d: [String: Any], _ key: String) throws -> Double {
        try XCTUnwrap((d[key] as? NSNumber)?.doubleValue, "missing number \(key)")
    }

    private func schedule(_ d: [String: Any]) throws -> Schedule {
        Schedule(epoch: (d["epoch"] as? NSNumber)?.intValue ?? 0, playing: try XCTUnwrap(d["playing"] as? Bool),
                 anchorHost: try num(d, "anchorHost"), anchorMedia: try num(d, "anchorMedia"),
                 cycle: (d["cycle"] as? NSNumber)?.doubleValue)
    }

    func testSharedVectors() throws {
        let v = try vectors()
        let tol = try num(v, "tolerance")
        let cases = try XCTUnwrap(v["cases"] as? [[String: Any]])
        XCTAssertGreaterThanOrEqual(cases.count, 20)
        for c in cases {
            let name = try XCTUnwrap(c["name"] as? String)
            let input = try XCTUnwrap(c["input"] as? [String: Any]), expect = try XCTUnwrap(c["expect"] as? [String: Any])
            switch try XCTUnwrap(c["op"] as? String) {
            case "clock":
                let k = ClockSync()
                for s in try XCTUnwrap(input["samples"] as? [[NSNumber]]) {
                    k.add(t1: s[0].doubleValue, t2: s[1].doubleValue, t3: s[2].doubleValue, t4: s[3].doubleValue)
                }
                XCTAssertEqual(k.count, (expect["count"] as? NSNumber)?.intValue, name)
                XCTAssertEqual(k.ready, expect["ready"] as? Bool, name)
                XCTAssertEqual(k.offset, try num(expect, "offset"), accuracy: tol, name)
                XCTAssertEqual(k.rtt, try num(expect, "rtt"), accuracy: tol, name)
            case "timeline":
                let t = Transport()
                t.schedule = try schedule(try XCTUnwrap(input["schedule"] as? [String: Any]))
                let off = try num(input, "offset")
                t.clockOffset = { off }
                XCTAssertEqual(try XCTUnwrap(t.timeline(atLocal: try num(input, "local")), name), try num(expect, "timeline"),
                               accuracy: tol, name)
            case "clipPosition":
                // The position inside a clip as SyncNode.expectedMedia computes it: wrap by the common loop (cycle)
                // or by the clip's own length, then hold the last frame of a clip shorter than the loop.
                let s = try schedule(try XCTUnwrap(input["schedule"] as? [String: Any]))
                let length = try num(input, "length")
                let period = (s.cycle ?? 0) > 0 ? s.cycle! : length
                let got = min(SyncNode.wrap(try num(input, "timeline"), period: period), length)
                XCTAssertEqual(got, try num(expect, "position"), accuracy: tol, name)
            default:
                XCTFail("unknown op in \(name)")
            }
        }
    }
}
