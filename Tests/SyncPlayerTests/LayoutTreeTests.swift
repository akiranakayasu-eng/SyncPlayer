import XCTest
@testable import SyncPlayer

/// L-: the layout tree of the movable UI areas (docs/check-items.md section L, docs/design/layout-schema.md).
final class LayoutTreeTests: XCTestCase {
    private struct VCase: Decodable { var name: String; var input: Layout?; var op: LayoutOp?; var load: String?; var expected: Layout? }
    private struct VFile: Decodable { var defaultLayout: Layout; var cases: [VCase]
        enum CodingKeys: String, CodingKey { case defaultLayout = "default", cases }
    }

    private func vectors() throws -> VFile {
        let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("docs/design/layout-vectors.json")
        return try JSONDecoder().decode(VFile.self, from: Data(contentsOf: url))
    }

    // L-1 Every case of the shared file (made by tools/layout_oracle.py, replayed by Rust too) gives the same answer.
    func testSharedVectors() throws {
        let v = try vectors()
        XCTAssertGreaterThanOrEqual(v.cases.count, 20)
        XCTAssertEqual(v.defaultLayout, Layout.standard)
        for c in v.cases {
            if let text = c.load {
                XCTAssertEqual(Layout.load(text), c.expected, c.name)
            } else if let input = c.input, let op = c.op {
                XCTAssertEqual(input.apply(op), c.expected, c.name)
            } else { XCTFail("bad case \(c.name)") }
        }
    }

    // L-2 The standard layout keeps every rule and survives a save / load round trip.
    func testStandardIsValidAndRoundTrips() {
        XCTAssertEqual(Layout.standard.problems(), [])
        XCTAssertEqual(Layout.load(Layout.standard.save()), Layout.standard)
    }

    // L-3 Only one Preview: a second one cannot be made, and the area holding it cannot be closed.
    func testPreviewStaysSingle() {
        let l = Layout.standard
        XCTAssertNil(l.split([0], axis: .v, ratio: 0.5, kind: .preview))
        XCTAssertNil(l.close([1, 0, 0]))
        XCTAssertNil(Layout(version: 1, root: .leaf([.preview])).close([]))
    }

    // L-4 Broken files fall back to the standard layout; a too-large `active` is only clamped.
    func testBrokenLoad() {
        XCTAssertEqual(Layout.load("{{{"), Layout.standard)
        XCTAssertEqual(Layout.load(#"{"version":1,"root":{"type":"area","tabs":["preview","nope"],"active":0,"collapsed":false}}"#), Layout.standard)
        XCTAssertEqual(Layout.load(#"{"version":1,"root":{"type":"split","axis":"h","ratio":1.5,"a":{"type":"area","tabs":["preview"],"active":0,"collapsed":false},"b":{"type":"area","tabs":["layers"],"active":0,"collapsed":false}}}"#), Layout.standard)
        let clamped = Layout.load(#"{"version":1,"root":{"type":"area","tabs":["preview","layers"],"active":7,"collapsed":false}}"#)
        XCTAssertEqual(clamped.root, .area(tabs: [.preview, .layers], active: 1, collapsed: false))
    }

    // L-5 Moving the last tab out of an area removes the area and its parent split folds away.
    func testEmptiedAreaCollapses() throws {
        let l = Layout.standard
        let m = try XCTUnwrap(l.moveTab(from: [1, 0, 0], tab: 0, to: [0], index: 0))   // Preview into the left area
        XCTAssertEqual(m.problems(), [])
        XCTAssertEqual(m.root.paths(areas: true).count, l.root.paths(areas: true).count - 1)
        XCTAssertEqual(m.root.kinds.count, l.root.kinds.count)
    }

    // L-6 Property test: many random operation sequences (refusals included) never break a rule.
    // Seeded, so a failure repeats; set LAYOUT_FUZZ=30000 to run far more steps.
    func testRandomOperationsKeepEveryRule() throws {
        let sequences = (ProcessInfo.processInfo.environment["LAYOUT_FUZZ"].flatMap(Int.init) ?? 600)
        var rng = SplitMix(seed: 20261208)
        var steps = 0, refused = 0
        for s in 0..<sequences {
            var l = Layout.standard
            for _ in 0..<60 {
                let op = randomOp(&rng, l)
                steps += 1
                guard let r = l.apply(op) else { refused += 1; continue }
                XCTAssertEqual(r.problems(), [], "sequence \(s): \(op)")
                XCTAssertEqual(Layout.load(r.save()), r, "round trip, sequence \(s)")
                let before = l.root.kinds.sorted { $0.rawValue < $1.rawValue }, after = r.root.kinds.sorted { $0.rawValue < $1.rawValue }
                switch op.op {
                case "split": XCTAssertEqual(after.count, before.count + 1)
                case "close": XCTAssertLessThan(after.count, before.count); XCTAssertTrue(Set(after).isSubset(of: Set(before)))
                default: XCTAssertEqual(after, before, "\(op.op) must not add or lose tabs")
                }
                let area = r.rects(width: 1000, height: 700).reduce(0.0) { $0 + $1.rect.w * $1.rect.h }
                XCTAssertEqual(area, 700_000, accuracy: 1e-6, "areas must tile the window")
                l = r
            }
        }
        XCTAssertGreaterThan(steps - refused, steps / 4, "the generator should make many valid steps")
    }

    // MARK: random operations (same idea as tools/layout_oracle.py)
    private struct SplitMix { var s: UInt64
        init(seed: UInt64) { s = seed }
        mutating func next() -> UInt64 { s &+= 0x9E3779B97F4A7C15; var z = s; z = (z ^ (z >> 30)) &* 0xBF58476D1CE4E5B9; z = (z ^ (z >> 27)) &* 0x94D049BB133111EB; return z ^ (z >> 31) }
        mutating func below(_ n: Int) -> Int { n <= 0 ? 0 : Int(next() % UInt64(n)) }
        mutating func unit() -> Double { Double(next() >> 11) / Double(1 << 53) }
    }
    private func randomOp(_ g: inout SplitMix, _ l: Layout) -> LayoutOp {
        let areas = l.root.paths(areas: true), splits = l.root.paths(areas: false)
        let junk: [[Int]] = [[], [0], [1], [0, 1, 1], [2], [0, 0, 0, 0, 0], [-1]]
        func pick(_ xs: [[Int]], _ g: inout SplitMix) -> [Int] { (!xs.isEmpty && g.unit() < 0.93) ? xs[g.below(xs.count)] : junk[g.below(junk.count)] }
        let ratios = [0.5, 0.25, 0.75, 0.01, 0.99, 1.0 / 3.0, g.unit()]
        let ratio = ratios[g.below(ratios.count)]
        switch g.below(7) {
        case 0: return LayoutOp(op: "split", path: pick(areas, &g), axis: g.below(2) == 0 ? .h : .v, ratio: ratio, kind: LayoutKind.allCases[g.below(LayoutKind.allCases.count)])
        case 1:
            let a = pick(areas, &g)
            let sib: [Int] = (!a.isEmpty && g.unit() < 0.8) ? Array(a.dropLast()) + [1 - a[a.count - 1]] : pick(areas, &g)
            return LayoutOp(op: "join", keep: a, remove: sib)
        case 2: return LayoutOp(op: "swap", a: pick(areas, &g), b: pick(areas, &g))
        case 3:
            let f = pick(areas, &g)
            var nt = 0; if case let .area(t, _, _)? = l.root.node(at: ArraySlice(f)) { nt = t.count }
            return LayoutOp(op: "moveTab", from: f, tab: g.below(nt + 1), to: pick(areas, &g), index: g.below(6))
        case 4: return LayoutOp(op: "resize", path: pick(splits, &g), ratio: ratio)
        case 5: return LayoutOp(op: "setCollapsed", path: pick(areas, &g), collapsed: g.below(2) == 0)
        default: return LayoutOp(op: "close", path: pick(areas, &g))
        }
    }
}
