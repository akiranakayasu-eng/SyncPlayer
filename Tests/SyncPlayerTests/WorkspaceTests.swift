import XCTest
@testable import SyncPlayer

/// Workspaces (docs/design/ui-check-plan.md, layers 2 and 4).
final class WorkspaceTests: XCTestCase {
    private func store(_ run: (LayoutStore, UserDefaults) throws -> Void) throws {
        let name = "WorkspaceTests.\(UUID().uuidString)"
        let d = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { d.removePersistentDomain(forName: name) }
        let s = LayoutStore(defaults: d)
        _ = s.current(width: 1174, height: 680)
        s.adopt()
        try run(s, d)
    }

    func testTheFirstSixAreSoundAndFitTheSmallestWindow() {
        XCTAssertEqual(WorkspaceSet.presets.map(\.id), ["import", "edit", "slice", "adjust", "seats", "show"])
        XCTAssertEqual(WorkspaceSet.presets.filter(\.locked).map(\.id), ["show"])
        for w in WorkspaceSet.presets {
            XCTAssertEqual(PanelLayout.parse(w.layout.jsonObject), w.layout, w.id)
            for (width, height) in [(894.0, 480.0), (1174, 680), (2554, 1300)] {
                let d = w.layout.drawn(width: width, height: height)
                for a in d.areas where a.strip == nil {
                    let area = w.layout.area(at: a.path)!
                    if area.collapsed { continue }
                    XCTAssertGreaterThanOrEqual(a.rect.width, area.tabs.map(\.smallest.width).max()! - 1e-6, "\(w.id) \(a.path) \(width)")
                    XCTAssertGreaterThanOrEqual(a.rect.height, area.tabs.map(\.smallest.height).max()! - 1e-6, "\(w.id) \(a.path) \(height)")
                }
            }
        }
    }

    func testTheOneLayoutFromBeforeBecomesEdit() throws {
        let name = "WorkspaceTests.\(UUID().uuidString)"
        let d = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { d.removePersistentDomain(forName: name) }
        let mine = PanelLayout.standard.dividing("a", axis: .v, share: 0.5, newFirst: false, kind: .audio)!
        d.set(mine.json(), forKey: LayoutStore.oldKey)
        let s = LayoutStore(defaults: d)
        XCTAssertEqual(s.layout, mine)
        XCTAssertEqual(s.workspaces?.current, "edit")
    }

    func testSwitchingKeepsEachOnesLayoutAndHiddenColumns() throws {
        try store { s, d in
            let edit = s.layout
            d.set(true, forKey: "ui.hideLeft")
            s.select("slice")
            XCTAssertFalse(d.bool(forKey: "ui.hideLeft"))
            d.set(true, forKey: "ui.hideRight")
            s.show("b" + "b", tab: 1)
            s.select("edit")
            XCTAssertTrue(d.bool(forKey: "ui.hideLeft"))
            XCTAssertFalse(d.bool(forKey: "ui.hideRight"))
            XCTAssertEqual(s.layout, edit)
            s.select("slice")
            XCTAssertTrue(d.bool(forKey: "ui.hideRight"))
            XCTAssertEqual(s.layout?.area(at: "bb")?.active, 1)
            // The next start shows the same one.
            let again = LayoutStore(defaults: d)
            XCTAssertEqual(again.workspaces, s.workspaces)
            XCTAssertEqual(again.workspaces?.current, "slice")
            s.step(1); XCTAssertEqual(s.workspaces?.current, "adjust")
            s.step(-3); XCTAssertEqual(s.workspaces?.current, "import")
            s.step(-1); XCTAssertEqual(s.workspaces?.current, "show")
            s.select(index: 4); XCTAssertEqual(s.workspaces?.current, "seats")
        }
    }

    func testALockedWorkspaceMovesNothingButShowsTabs() throws {
        try store { s, _ in
            s.select("seats")
            s.setLocked(true)
            let before = s.layout
            s.change { $0.dividing("aa", axis: .h, share: 0.5, newFirst: false, kind: .audio) }
            XCTAssertEqual(s.layout, before)
            s.change(evenLocked: true) { $0.setCollapsed("b", false) }
            s.show("b", tab: 1)
            XCTAssertEqual(s.layout?.area(at: "b")?.active, 1)
            XCTAssertEqual(s.layout?.area(at: "b")?.collapsed, false)
        }
    }

    func testAddRenameRemoveAndReset() throws {
        try store { s, _ in
            s.add(name: "  Mine ")
            XCTAssertEqual(s.workspaces?.list.count, 7)
            XCTAssertEqual(s.workspaces.map { WorkspaceSet.title($0.shown) }, "Mine")
            s.rename("Yours")
            XCTAssertEqual(s.workspaces?.shown.name, "Yours")
            s.rename("   ")
            XCTAssertEqual(s.workspaces?.shown.name, "Yours")
            s.duplicate()
            XCTAssertEqual(s.workspaces?.list.count, 8)
            s.remove(); s.remove()
            XCTAssertEqual(s.workspaces?.list.count, 6)
            s.select("show")
            s.setLocked(false)
            s.change { $0.close("bb") }
            s.reset()
            XCTAssertEqual(s.workspaces?.shown, WorkspaceSet.presets[5])
            s.add(name: "Mine")
            s.resetAll()
            XCTAssertEqual(s.workspaces?.list.map(\.id), WorkspaceSet.presets.map(\.id))
            XCTAssertEqual(s.workspaces?.current, "edit")
        }
    }

    func testExportAndImport() throws {
        try store { s, _ in
            s.add(name: "Mine")
            s.change { $0.dividing("a", axis: .v, share: 0.5, newFirst: false, kind: .audio) }
            let file = try XCTUnwrap(s.workspaces?.json())
            try self.store { other, _ in
                XCTAssertEqual(other.take(file), 1)   // the six are here already
                XCTAssertEqual(other.workspaces?.list.last?.name, "Mine")
                XCTAssertEqual(other.workspaces?.list.last?.layout, s.layout)
                XCTAssertEqual(other.workspaces?.current, "edit")
                XCTAssertEqual(other.take(Data("{}".utf8)), 0)
                XCTAssertEqual(other.take(Data("not json".utf8)), 0)
            }
        }
    }

    /// Whatever is done with the workspaces, the set stays sound and reads back the same.
    func testRandomWorkspaceOperations() {
        var seed: UInt64 = 4
        func random(_ n: Int) -> Int {
            seed = seed &* 6364136223846793005 &+ 1442695040888963407
            return Int((seed >> 33) % UInt64(n))
        }
        for _ in 0..<200 {
            var w = WorkspaceSet(edit: .standard)
            var other = WorkspaceSet(edit: .standard)
            for _ in 0..<80 {
                let hiding = HiddenColumns(left: random(2) == 0, right: random(2) == 0, status: random(2) == 0)
                switch random(11) {
                case 0: _ = w.select(w.list[random(w.list.count)].id, hiding: hiding)
                case 1: w.add(name: "n\(random(5))", hiding: hiding)
                case 2: w.duplicate(hiding: hiding)
                case 3: w.rename("r\(random(5))")
                case 4: _ = w.remove()
                case 5: w.setLocked(random(2) == 0)
                case 6: w.reset(edit: .standard)
                case 7: _ = w.select(w.neighbour(random(9) - 4), hiding: hiding)
                case 8: _ = w.take(other.json())
                case 9: other = w
                default:
                    let paths = w.shown.layout.root.areas().map(\.path)
                    if let l = w.shown.layout.dividing(paths[random(paths.count)], axis: random(2) == 0 ? .h : .v, share: 0.5, newFirst: random(2) == 0, kind: .debug),
                       l.root.areas().count <= PanelLayout.mostAreas { w.setLayout(l) }
                }
                XCTAssertFalse(w.list.isEmpty)
                XCTAssertLessThanOrEqual(w.list.count, WorkspaceSet.most)
                XCTAssertEqual(Set(w.list.map(\.id)).count, w.list.count)
                XCTAssertTrue(w.list.contains { $0.id == w.current })
                let read = WorkspaceSet(data: w.json())
                XCTAssertEqual(read?.list, w.list)
                XCTAssertEqual(read?.current, w.current)
            }
        }
    }
}
