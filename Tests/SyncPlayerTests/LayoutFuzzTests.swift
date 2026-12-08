import XCTest
@testable import SyncPlayer

/// G-: property / fuzz test of the layout tree (docs/design/ui-check-plan.md, layer 1 and 4).
/// cross/proto/tests/layout_fuzz.rs makes the very same random operations; both must end with the digest in
/// docs/design/layout-fuzz-digest.txt, so Swift and Rust cannot drift apart on cases nobody wrote by hand.
final class LayoutFuzzTests: XCTestCase {
    // The generator. Keep it identical to the Rust file: the order of every draw matters.
    private struct SplitMix {
        var s: UInt64
        mutating func next() -> UInt64 {
            s = s &+ 0x9E37_79B9_7F4A_7C15
            var z = s
            z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
            z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
            return z ^ (z >> 31)
        }
        mutating func below(_ n: Int) -> Int { n <= 0 ? 0 : Int(next() % UInt64(n)) }
        mutating func unit() -> Double { Double(next() >> 11) / 9007199254740992.0 }
    }

    private static let junk = ["", "a", "b", "ab", "bbbb", "x", "aaaaaa"]

    private func paths(_ n: LayoutNode, areas: Bool, _ prefix: String = "") -> [String] {
        switch n {
        case .area: return areas ? [prefix] : []
        case let .split(_, _, a, b):
            return (areas ? [] : [prefix]) + paths(a, areas: areas, prefix + "a") + paths(b, areas: areas, prefix + "b")
        }
    }

    private func pick(_ g: inout SplitMix, _ list: [String]) -> String {
        let u = g.unit()
        if !list.isEmpty && u < 0.93 { return list[g.below(list.count)] }
        return Self.junk[g.below(Self.junk.count)]
    }

    private enum Step { case split(String, LayoutAxis, Double, PanelKind), join(String, String), swap(String, String)
        case moveTab(String, Int, String, Int), resize(String, Double), collapse(String, Bool), close(String) }

    private func randomStep(_ g: inout SplitMix, _ l: PanelLayout) -> Step {
        let areas = paths(l.root, areas: true), splits = paths(l.root, areas: false)
        let kind = g.below(7)
        let u = g.unit()
        let ratios: [Double] = [0.5, 0.25, 0.75, 0.01, 0.99, 1.0 / 3.0, u]
        let ratio = ratios[g.below(7)]
        switch kind {
        case 0:
            let p = pick(&g, areas); let ax: LayoutAxis = g.below(2) == 0 ? .h : .v
            let k = PanelKind.allCases[g.below(PanelKind.allCases.count)]
            return .split(p, ax, ratio, k)
        case 1:
            let a = pick(&g, areas); let u2 = g.unit()
            var b: String
            if !a.isEmpty && u2 < 0.8 { b = String(a.dropLast()) + (a.last == "a" ? "b" : "a") } else { b = pick(&g, areas) }
            return .join(a, b)
        case 2:
            let a = pick(&g, areas); let b = pick(&g, areas)
            return .swap(a, b)
        case 3:
            let f = pick(&g, areas)
            var nt = 0
            if let x = l.area(at: f) { nt = x.tabs.count }
            let tab = g.below(nt + 1); let to = pick(&g, areas); let index = g.below(6)
            return .moveTab(f, tab, to, index)
        case 4: return .resize(pick(&g, splits), ratio)
        case 5:
            let p = pick(&g, areas); let c = g.below(2) == 0
            return .collapse(p, c)
        default: return .close(pick(&g, areas))
        }
    }

    private func run(_ s: Step, _ l: PanelLayout) -> PanelLayout? {
        switch s {
        case let .split(p, ax, r, k): return l.split(p, axis: ax, ratio: r, kind: k)
        case let .join(a, b): return l.join(keep: a, remove: b)
        case let .swap(a, b): return l.swap(a, b)
        case let .moveTab(f, t, to, i): return l.moveTab(from: f, tab: t, to: to, index: i)
        case let .resize(p, r): return l.resize(p, ratio: r)
        case let .collapse(p, c): return l.setCollapsed(p, c)
        case let .close(p): return l.close(p)
        }
    }

    // A text form of a tree that both languages write the same way (ratios as whole parts per billion).
    private func canon(_ n: LayoutNode) -> String {
        switch n {
        case let .area(x): return "A[" + x.tabs.map(\.rawValue).joined(separator: ",") + "]\(x.active)" + (x.collapsed ? "c" : "")
        case let .split(axis, ratio, a, b): return "S\(axis.rawValue)\(Int((ratio * 1e9).rounded()))(" + canon(a) + "," + canon(b) + ")"
        }
    }

    private struct Fnv { var h: UInt64 = 0xCBF2_9CE4_8422_2325
        mutating func add(_ s: String) { for b in s.utf8 { h = (h ^ UInt64(b)) &* 0x0000_0100_0000_01B3 } }
    }

    /// Everything a tree must keep, whatever was done to it. Returns the problems.
    private func problems(_ l: PanelLayout) -> [String] {
        var e: [String] = []
        func go(_ n: LayoutNode, _ depth: Int) {
            switch n {
            case let .split(_, r, a, b):
                if !(r >= 0.05 && r <= 0.95) { e.append("ratio \(r)") }
                if depth >= PanelLayout.maxDepth { e.append("too deep") }
                go(a, depth + 1); go(b, depth + 1)
            case let .area(x):
                if x.tabs.isEmpty { e.append("empty area") } else if x.active < 0 || x.active >= x.tabs.count { e.append("active \(x.active)") }
            }
        }
        go(l.root, 0)
        if kinds(l.root).filter({ $0 == .preview }).count != 1 { e.append("preview count") }
        return e
    }
    private func kinds(_ n: LayoutNode) -> [PanelKind] {
        switch n {
        case let .area(x): return x.tabs
        case let .split(_, _, a, b): return kinds(a) + kinds(b)
        }
    }

    // G-6 600 random sequences x 60 steps (refusals included): rules, JSON round trip and tab counts hold,
    // and the end state is the same one Rust reaches (the digest). LAYOUT_FUZZ=30000 runs far more; then
    // the digest is only printed, not compared.
    func testRandomOperationsKeepEveryRule() throws {
        let custom = ProcessInfo.processInfo.environment["LAYOUT_FUZZ"].flatMap(Int.init)
        let sequences = custom ?? 600
        var g = SplitMix(s: 20_261_208)
        var fnv = Fnv(); var valid = 0, refused = 0
        for s in 0..<sequences {
            var l = PanelLayout.standard
            for i in 0..<60 {
                let step = randomStep(&g, l)
                guard let r = run(step, l) else { refused += 1; fnv.add("x"); continue }
                valid += 1
                XCTAssertEqual(problems(r), [], "sequence \(s) step \(i): \(step)")
                // Ratios come back within 1e-9 (JSON text does not keep the last binary digit), everything else exactly.
                XCTAssertEqual(canon(PanelLayout.load(r.json()).root), canon(r.root), "round trip, sequence \(s) step \(i): \(step)")
                let before = kinds(l.root).map(\.rawValue).sorted(), after = kinds(r.root).map(\.rawValue).sorted()
                switch step {
                case .split: XCTAssertEqual(after.count, before.count + 1, "\(step)")
                case .close: XCTAssertLessThan(after.count, before.count, "\(step)")
                default: XCTAssertEqual(after, before, "\(step) must not add or lose tabs")
                }
                fnv.add(canon(r.root)); l = r
            }
        }
        let digest = String(format: "%016llx", fnv.h) + " valid=\(valid) refused=\(refused)"
        print("LAYOUT_FUZZ_DIGEST sequences=\(sequences) \(digest)")
        XCTAssertGreaterThan(valid, (valid + refused) / 4, "the generator should make many valid steps")
        if custom == nil {
            let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
                .appendingPathComponent("docs/design/layout-fuzz-digest.txt")
            let want = (try? String(contentsOf: url, encoding: .utf8))?.trimmingCharacters(in: .whitespacesAndNewlines)
            XCTAssertEqual(digest, want, "Swift and Rust must reach the same end state (docs/design/layout-fuzz-digest.txt)")
        }
    }
}
