import XCTest
@testable import SyncPlayer

/// docs/design/slice-vectors.json: shared test data of what a Slice shows (docs/core/core-spec.md 2.1).
/// Only inside/outside of test points is compared (never pixels). The expected values come from
/// tools/gen-slice-vectors.py, which writes the rules down independently of this code.
final class SliceVectorTests: XCTestCase {
    func testSharedVectors() throws {
        let file = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .appendingPathComponent("../../docs/design/slice-vectors.json").standardized
        let v = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any])
        let cases = try XCTUnwrap(v["cases"] as? [[String: Any]])
        XCTAssertGreaterThanOrEqual(cases.count, 20)
        var checked = 0
        for c in cases {
            let name = try XCTUnwrap(c["name"] as? String)
            let shape = try XCTUnwrap(c["shape"] as? [String: Any])
            let paths = try XCTUnwrap(c["paths"] as? [[String: Any]])
            let json: [String: Any] = [
                "id": "k", "name": "vector", "shape": shape["points"] ?? [], "open": (shape["open"] as? Bool) ?? false,
                "paths": paths, "invert": (c["invert"] as? Bool) ?? false,
            ]
            let cut = try JSONDecoder().decode(Cut.self, from: JSONSerialization.data(withJSONObject: json))
            let mask = SliceGeometry.mask(cut, in: CGRect(x: 0, y: 0, width: 1, height: 1))
            let points = try XCTUnwrap(c["points"] as? [[Double]]), expect = try XCTUnwrap(c["expect"] as? [Bool])
            XCTAssertEqual(points.count, expect.count, name)
            for (p, want) in zip(points, expect) {
                // the mask lives in Quartz space (y up); the vectors use the picture's (0,0) = top left
                XCTAssertEqual(mask.contains(CGPoint(x: p[0], y: 1 - p[1])), want, "\(name) at \(p)")
                checked += 1
            }
        }
        XCTAssertGreaterThan(checked, 3000)
    }
}
