import XCTest
@testable import SyncPlayer

/// How the layout is put on screen (docs/design/ui-check-plan.md, layer 2).
final class LayoutDrawTests: XCTestCase {
    private func overlap(_ a: LayoutRect, _ b: LayoutRect) -> Double {
        max(0, min(a.x + a.width, b.x + b.width) - max(a.x, b.x)) * max(0, min(a.y + a.height, b.y + b.height) - max(a.y, b.y))
    }

    /// What is shown stays inside the space, never overlaps and fills it.
    @discardableResult
    private func check(_ layout: PanelLayout, _ width: Double, _ height: Double, hidden: Set<String> = [],
                       file: StaticString = #filePath, line: UInt = #line) -> DrawnLayout {
        let d = layout.drawn(width: width, height: height, hidden: hidden)
        XCTAssertEqual(d.areas.map(\.path).sorted(), layout.root.areas().map(\.path).sorted(), file: file, line: line)
        let all = d.areas.filter { !$0.hidden }.map(\.rect) + d.handles.map(\.rect)
        var sum = 0.0
        for (i, r) in all.enumerated() {
            sum += r.width * r.height
            if r.width < -1e-6 || r.height < -1e-6 || r.x < -1e-6 || r.y < -1e-6
                || r.x + r.width > width + 1e-6 || r.y + r.height > height + 1e-6 {
                XCTFail("outside \(width) x \(height) hidden \(hidden): \(r)", file: file, line: line); return d
            }
            for s in all[(i + 1)...] where overlap(r, s) > 1e-6 {
                XCTFail("overlap at \(width) x \(height) hidden \(hidden): \(r) \(s)", file: file, line: line); return d
            }
        }
        XCTAssertEqual(sum, width * height, accuracy: 1e-3, "gap at \(width) x \(height) hidden \(hidden)", file: file, line: line)
        return d
    }

    private func rect(_ d: DrawnLayout, _ path: String) -> LayoutRect { d.areas.first { $0.path == path }!.rect }

    private func hiddenSets(_ layout: PanelLayout) -> [Set<String>] {
        let edges = [layout.areas(on: .left), layout.areas(on: .right), layout.areas(on: .bottom)]
        return (0..<8).map { bits in
            edges.indices.reduce(into: Set<String>()) { if bits & (1 << $1) != 0 { $0.formUnion(edges[$1]) } }
        }
    }

    func testFirstDayWindowHasTodaysSizes() {
        let l = PanelLayout.fitted(width: 1174, height: 680, left: 250, right: 380, bottom: 170)
        let d = check(l, 1174, 680)
        XCTAssertEqual(rect(d, "a").width, 250, accuracy: 1e-6)
        XCTAssertEqual(rect(d, "bb").width, 380, accuracy: 1e-6)
        XCTAssertEqual(rect(d, "bab").height, 170, accuracy: 1e-6)
        XCTAssertEqual(rect(d, "baa").x, 259, accuracy: 1e-6)
    }

    func testEdges() {
        XCTAssertEqual(PanelLayout.standard.areas(on: .left), ["a"])
        XCTAssertEqual(PanelLayout.standard.areas(on: .right), ["bb"])
        XCTAssertEqual(PanelLayout.standard.areas(on: .bottom), ["bab"])
    }

    func testEveryWindowSizeAndHiddenColumn() {
        let l = PanelLayout.fitted(width: 1174, height: 680, left: 250, right: 380, bottom: 170)
        for width in stride(from: 894.0, through: 2560, by: 37) {
            for height in stride(from: 480.0, through: 1400, by: 41) {
                for hidden in hiddenSets(l) {
                    let d = check(l, width, height, hidden: hidden)
                    for a in d.areas where !a.hidden {
                        let kinds = l.area(at: a.path)!.tabs
                        XCTAssertGreaterThanOrEqual(a.rect.width, kinds.map(\.smallest.width).max()! - 1e-6, "\(a.path) \(width) x \(height) \(hidden)")
                        XCTAssertGreaterThanOrEqual(a.rect.height, kinds.map(\.smallest.height).max()! - 1e-6, "\(a.path) \(width) x \(height) \(hidden)")
                    }
                }
            }
        }
    }

    /// Hiding one column leaves the others as wide as they were: the preview takes the room.
    func testHidingKeepsTheOtherColumns() {
        let l = PanelLayout.fitted(width: 1400, height: 800, left: 250, right: 380, bottom: 170)
        let noLeft = check(l, 1400, 800, hidden: ["a"])
        XCTAssertEqual(rect(noLeft, "bb").width, 380, accuracy: 1e-6)
        XCTAssertEqual(rect(noLeft, "baa").x, 0, accuracy: 1e-6)
        let noRight = check(l, 1400, 800, hidden: ["bb"])
        XCTAssertEqual(rect(noRight, "a").width, 250, accuracy: 1e-6)
        XCTAssertEqual(rect(noRight, "baa").width, 1400 - 259, accuracy: 1e-6)
        let noBottom = check(l, 1400, 800, hidden: ["bab"])
        XCTAssertEqual(rect(noBottom, "baa").height, 800, accuracy: 1e-6)
    }

    func testCollapsedAreaIsAStrip() throws {
        let l = PanelLayout.fitted(width: 1400, height: 800, left: 250, right: 380, bottom: 170)
        let right = try XCTUnwrap(l.setCollapsed("bb", true))
        let d = check(right, 1400, 800)
        XCTAssertEqual(rect(d, "bb").width, 24, accuracy: 1e-6)
        XCTAssertEqual(d.areas.first { $0.path == "bb" }?.strip, .h)
        let bottom = try XCTUnwrap(l.setCollapsed("bab", true))
        XCTAssertEqual(rect(check(bottom, 1400, 800), "bab").height, 24, accuracy: 1e-6)
    }

    /// Dragging a divider by nothing keeps the ratio; dragging it by 40 pt moves it 40 pt.
    func testDraggingADivider() throws {
        let l = PanelLayout.fitted(width: 1400, height: 800, left: 250, right: 380, bottom: 170)
        for hidden in hiddenSets(l) {
            for h in l.drawn(width: 1400, height: 800, hidden: hidden).handles {
                guard case .split(_, let ratio, _, _)? = l.node(at: h.path) else { return XCTFail(h.path) }
                XCTAssertEqual(h.ratio(forFirst: h.first), ratio, accuracy: 1e-9, "\(h.path) \(hidden)")
                let moved = try XCTUnwrap(l.resize(h.path, ratio: h.ratio(forFirst: h.first + 40)))
                let after = try XCTUnwrap(moved.drawn(width: 1400, height: 800, hidden: hidden).handles.first { $0.path == h.path })
                XCTAssertEqual(after.first, min(h.first + 40, h.range.upperBound), accuracy: 1e-6, "\(h.path) \(hidden)")
            }
        }
    }

    /// Only the two areas at the divider change: the other columns keep their size.
    func testDraggingADividerLeavesTheOthers() throws {
        let l = PanelLayout.fitted(width: 1400, height: 800, left: 250, right: 380, bottom: 170)
        let before = l.drawn(width: 1400, height: 800)
        let root = try XCTUnwrap(before.handles.first { $0.path == "" })
        let wider = check(try XCTUnwrap(l.moving(root, toFirst: 300)), 1400, 800)
        XCTAssertEqual(rect(wider, "a").width, 300, accuracy: 1e-6)
        XCTAssertEqual(rect(wider, "bb").width, 380, accuracy: 1e-6)
        XCTAssertEqual(rect(wider, "baa").width, rect(before, "baa").width - 50, accuracy: 1e-6)
        let right = try XCTUnwrap(before.handles.first { $0.path == "b" })
        let narrower = check(try XCTUnwrap(l.moving(right, toFirst: right.first + 60)), 1400, 800)
        XCTAssertEqual(rect(narrower, "bb").width, 320, accuracy: 1e-6)
        XCTAssertEqual(rect(narrower, "a").width, 250, accuracy: 1e-6)
    }

    /// After any sequence of moves, splits, joins, resizes and collapses, the drawing is still sound.
    func testRandomLayoutsDraw() {
        var seed: UInt64 = 458_2
        func random(_ n: Int) -> Int {
            seed = seed &* 6364136223846793005 &+ 1442695040888963407
            return Int((seed >> 33) % UInt64(n))
        }
        let kinds = PanelKind.allCases
        for _ in 0..<400 {
            var l = PanelLayout.standard
            for _ in 0..<40 {
                let paths = l.root.areas().map(\.path)
                let p = paths[random(paths.count)], q = paths[random(paths.count)]
                let next: PanelLayout?
                switch random(6) {
                case 0: next = l.split(p, axis: random(2) == 0 ? .h : .v, ratio: Double(random(100)) / 100, kind: kinds[1 + random(kinds.count - 1)])
                case 1: next = l.join(keep: p, remove: q)
                case 2: next = l.moveTab(from: p, tab: random(3), to: q, index: random(3))
                case 3: next = l.resize(String(p.dropLast()), ratio: Double(random(100)) / 100)
                case 4: next = l.setCollapsed(p, random(2) == 0)
                default: next = l.close(p)
                }
                if let next, next.root.areas().count <= 12 { l = next }
            }
            let sets = hiddenSets(l)
            check(l, Double(300 + random(2000)), Double(200 + random(1200)), hidden: sets[random(sets.count)])
        }
    }

    func testMigrationTakesThisMacsWidthsTabsAndOrder() throws {
        let name = "LayoutDrawTests.\(UUID().uuidString)"
        let d = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { d.removePersistentDomain(forName: name) }
        d.set(320, forKey: "ui.sidebarWidth")
        d.set(460, forKey: "ui.inspectorWidth")
        d.set(220, forKey: "ui.statusHeight")
        d.set(1, forKey: "ui.leftTab")
        d.set(3, forKey: "ui.bottomTab")
        d.set("3,0,1,2", forKey: "ui.tabOrder.bottom")
        let l = LayoutStore.migrated(d, width: 1500, height: 800)
        XCTAssertEqual(l.area(at: "a"), LayoutArea(tabs: [.layers, .footage], active: 1))
        XCTAssertEqual(l.area(at: "bab"), LayoutArea(tabs: [.debug, .screens, .seatMap, .audio], active: 3))
        let drawn = check(l, 1500, 800)
        XCTAssertEqual(rect(drawn, "a").width, 320, accuracy: 1e-6)
        XCTAssertEqual(rect(drawn, "bb").width, 460, accuracy: 1e-6)
        XCTAssertEqual(rect(drawn, "bab").height, 220, accuracy: 1e-6)
    }

    func testStoreKeepsTheLayout() throws {
        let name = "LayoutDrawTests.\(UUID().uuidString)"
        let d = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { d.removePersistentDomain(forName: name) }
        let store = LayoutStore(defaults: d)
        XCTAssertNil(store.layout)
        _ = store.current(width: 1174, height: 680)
        store.activate(.audio)
        XCTAssertEqual(LayoutStore(defaults: d).layout, store.layout)
        XCTAssertEqual(store.layout?.area(at: "bab")?.active, 2)
        store.change { $0.moveTab(from: "a", tab: 1, to: "bab", index: 4) }
        XCTAssertEqual(LayoutStore(defaults: d).layout?.area(at: "a")?.tabs, [.layers])
        store.reset()
        XCTAssertEqual(store.layout?.area(at: "a")?.tabs, [.layers, .footage])
    }

    /// Workspaces that share a panel share its view's name, and reordering tabs keeps it (no rebuilding).
    func testAreaNamesFollowTheirPanels() {
        func names(_ root: LayoutNode) -> [String] {
            let l = PanelLayout(root: root)
            return l.slots(l.drawn(width: 1200, height: 800).areas).map(\.key).sorted()
        }
        let one = LayoutNode.split(axis: .h, ratio: 0.5, a: .area(LayoutArea(tabs: [.layers, .footage], active: 0)), b: .area(LayoutArea(tabs: [.preview], active: 0)))
        let two = LayoutNode.split(axis: .h, ratio: 0.3, a: .area(LayoutArea(tabs: [.preview], active: 0)), b: .area(LayoutArea(tabs: [.footage, .layers], active: 1)))
        XCTAssertEqual(names(one), names(two))
        let twice = LayoutNode.split(axis: .v, ratio: 0.5, a: .area(LayoutArea(tabs: [.debug], active: 0)), b: .area(LayoutArea(tabs: [.debug], active: 0)))
        XCTAssertEqual(Set(names(twice)).count, 2)
    }
}
