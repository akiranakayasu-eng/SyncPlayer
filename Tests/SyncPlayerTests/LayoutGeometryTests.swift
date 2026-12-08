import XCTest
@testable import SyncPlayer

/// Where the areas are drawn (docs/design/ui-check-plan.md, layer 2). The shared numbers are also checked by
/// cross/proto/tests/layout_geometry.rs.
final class LayoutGeometryTests: XCTestCase {
    private func overlap(_ a: LayoutRect, _ b: LayoutRect) -> Double {
        let w = min(a.x + a.width, b.x + b.width) - max(a.x, b.x)
        let h = min(a.y + a.height, b.y + b.height) - max(a.y, b.y)
        return max(w, 0) * max(h, 0)
    }

    /// Areas and dividers stay inside the window, never overlap, and together are the whole window.
    private func check(_ layout: PanelLayout, _ width: Double, _ height: Double, handle: Double = 8) {
        let f = layout.rects(width: width, height: height, handle: handle)
        let all = (f.areas + f.handles).map(\.rect)
        var sum = 0.0
        for (i, r) in all.enumerated() {
            sum += r.width * r.height
            if r.width < -1e-9 || r.height < -1e-9 || r.x < -1e-9 || r.y < -1e-9
                || r.x + r.width > width + 1e-6 || r.y + r.height > height + 1e-6 {
                return XCTFail("outside \(width) x \(height): \(r)")
            }
            for s in all[(i + 1)...] where overlap(r, s) > 1e-6 { return XCTFail("overlap at \(width) x \(height): \(r) \(s)") }
        }
        XCTAssertEqual(sum, width * height, accuracy: max(1e-6, width * height * 1e-12))
    }

    func testStandardLayoutFillsEveryWindow() {
        for width in stride(from: 320.0, through: 3840, by: 40) {
            for height in stride(from: 240.0, through: 2160, by: 30) { check(.standard, width, height) }
        }
    }

    func testRandomTreesFillTheWindow() {
        var seed: UInt64 = 20261208
        func random(_ n: Int) -> Int {
            seed = seed &* 6364136223846793005 &+ 1442695040888963407
            return Int((seed >> 33) % UInt64(n))
        }
        func tree(_ depth: Int) -> LayoutNode {
            if depth >= 6 || random(3) == 0 { return .area(LayoutArea(tabs: [.debug])) }
            return .split(axis: random(2) == 0 ? .h : .v, ratio: 0.05 + Double(random(91)) / 100,
                          a: tree(depth + 1), b: tree(depth + 1))
        }
        for _ in 0..<2000 {
            let layout = PanelLayout(root: tree(0))
            check(layout, Double(random(3000)), Double(random(2000)), handle: Double(random(12)))
        }
    }

    func testTooSmallIsListedOnlyForSmallWindows() {
        XCTAssertFalse(PanelLayout.standard.rects(width: 320, height: 240, handle: 8).tooSmall.isEmpty)
        XCTAssertTrue(PanelLayout.standard.rects(width: 1600, height: 1000, handle: 8).tooSmall.isEmpty)
    }

    func testSharedVectors() throws {
        let file = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .appendingPathComponent("../../docs/design/layout-geometry-vectors.json").standardized
        let v = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any])
        let cases = try XCTUnwrap(v["cases"] as? [[String: Any]])
        XCTAssertGreaterThanOrEqual(cases.count, 10)
        for c in cases {
            let name = try XCTUnwrap(c["name"] as? String)
            func n(_ key: String) throws -> Double { try XCTUnwrap(c[key] as? NSNumber, name).doubleValue }
            let layout = try XCTUnwrap(PanelLayout.parse(XCTUnwrap(c["layout"])), name)
            let f = layout.rects(width: try n("width"), height: try n("height"), handle: try n("handle"), minSide: try n("minSide"))
            func same(_ got: [LayoutPlace], _ key: String) throws {
                let want = try XCTUnwrap(c[key] as? [String: [NSNumber]], name)
                XCTAssertEqual(Set(got.map(\.path)), Set(want.keys), name)
                for p in got {
                    let w = try XCTUnwrap(want[p.path], name).map(\.doubleValue)
                    for (x, y) in zip([p.rect.x, p.rect.y, p.rect.width, p.rect.height], w) {
                        XCTAssertEqual(x, y, accuracy: 1e-6, "\(name) \(key) \(p.path)")
                    }
                }
            }
            try same(f.areas, "areas")
            try same(f.handles, "handles")
            XCTAssertEqual(f.tooSmall.sorted(), try XCTUnwrap(c["tooSmall"] as? [String], name).sorted(), name)
        }
    }
}
