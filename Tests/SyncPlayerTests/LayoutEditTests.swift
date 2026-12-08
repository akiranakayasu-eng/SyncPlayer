import XCTest
@testable import SyncPlayer

/// Corner drags, edge drops and the area menu (docs/design/ui-check-plan.md, layer 2).
final class LayoutEditTests: XCTestCase {
    private let standard = PanelLayout.fitted(width: 1400, height: 800, left: 250, right: 380, bottom: 170)
    private var areas: [DrawnArea] { standard.drawn(width: 1400, height: 800).areas }
    private func rect(_ path: String) -> LayoutRect { areas.first { $0.path == path }!.rect }

    private func action(_ path: String, _ corner: LayoutCorner, to: (x: Double, y: Double), swapping: Bool = false) -> CornerAction? {
        let r = rect(path)
        let start = (x: corner.isLeft ? r.x + 2 : r.x + r.width - 2, y: corner.isTop ? r.y + 2 : r.y + r.height - 2)
        return standard.cornerAction(from: path, corner: corner, start: start, point: to, swapping: swapping, areas: areas)
    }

    func testDraggingInwardSplitsTheWayItWasDragged() throws {
        let r = rect("baa")
        let a = try XCTUnwrap(action("baa", .topRight, to: (r.x + r.width - 300, r.y + 20)))
        guard case .split(let path, let axis, let share, let newFirst) = a else { return XCTFail("\(a)") }
        XCTAssertEqual(path, "baa"); XCTAssertEqual(axis, .h); XCTAssertFalse(newFirst)
        XCTAssertEqual(share, 300 / r.width, accuracy: 1e-9)
        let l = try XCTUnwrap(standard.applying(a))
        XCTAssertEqual(l.area(at: "baaa")?.tabs, [.preview])
        XCTAssertEqual(l.area(at: "baab")?.tabs, [.screens])   // the preview is never twice
        let d = l.drawn(width: 1400, height: 800)
        XCTAssertEqual(d.areas.first { $0.path == "baab" }!.rect.width, 300, accuracy: 6)

        // From the bottom left corner upwards: the new area is below.
        let left = rect("a")
        let b = try XCTUnwrap(action("a", .bottomLeft, to: (left.x + 10, left.y + left.height - 200)))
        guard case .split(_, let ax, _, let first) = b else { return XCTFail("\(b)") }
        XCTAssertEqual(ax, .v); XCTAssertFalse(first)
        XCTAssertEqual(standard.applying(b)?.area(at: "ab")?.tabs, [.layers])
        // From the top left corner downwards: the new area is above.
        let c = try XCTUnwrap(action("a", .topLeft, to: (left.x + 10, left.y + 300)))
        XCTAssertEqual(standard.applying(c)?.area(at: "aa")?.tabs, [.layers])
        XCTAssertEqual(standard.applying(c)?.area(at: "ab")?.tabs, [.layers, .footage])
    }

    func testTooSmallASplitDoesNothing() {
        let r = rect("a")   // 250 wide: no room for two columns of 200
        XCTAssertNil(action("a", .topRight, to: (r.x + r.width - 100, r.y + 5)))
        XCTAssertNil(action("a", .topRight, to: (r.x + r.width - 10, r.y + 5)))
    }

    func testDraggingIntoTheOtherHalfJoins() throws {
        let preview = rect("baa"), bottom = rect("bab")
        let a = try XCTUnwrap(action("baa", .bottomLeft, to: (bottom.x + 40, bottom.y + 40)))
        XCTAssertEqual(a, .join(keep: "baa", remove: "bab"))
        let l = try XCTUnwrap(standard.applying(a))
        XCTAssertEqual(l.area(at: "ba")?.tabs, [.preview, .screens, .seatMap, .audio, .debug])
        // The preview's area is never the one that goes, and only the same split's other half can.
        XCTAssertNil(action("bab", .topLeft, to: (preview.x + 40, preview.y + 40)))
        XCTAssertNil(action("a", .topRight, to: (preview.x + 40, preview.y + 40)))
    }

    func testSplitThenJoinLeavesThingsAsTheyWere() throws {
        for path in ["a", "baa", "bab", "bb"] {
            let two = try XCTUnwrap(standard.dividing(path, axis: .v, share: 0.4, newFirst: false, kind: standard.area(at: path)!.tabs[0].copied))
            XCTAssertEqual(two.applying(.join(keep: path + "a", remove: path + "b")), standard, path)
        }
    }

    func testCommandDragSwaps() throws {
        let p = rect("bb")
        let a = try XCTUnwrap(action("a", .topLeft, to: (p.x + 50, p.y + 50), swapping: true))
        let l = try XCTUnwrap(standard.applying(a))
        XCTAssertEqual(l.area(at: "a")?.tabs, [.properties, .setup, .guide])
        XCTAssertEqual(l.area(at: "bb")?.tabs, [.layers, .footage])
    }

    func testDropZones() {
        let r = LayoutRect(x: 100, y: 100, width: 400, height: 200)
        XCTAssertEqual(DropZone.at(x: 300, y: 200, in: r), .tab)
        XCTAssertEqual(DropZone.at(x: 120, y: 200, in: r), .left)
        XCTAssertEqual(DropZone.at(x: 480, y: 200, in: r), .right)
        XCTAssertEqual(DropZone.at(x: 300, y: 110, in: r), .top)
        XCTAssertEqual(DropZone.at(x: 300, y: 290, in: r), .bottom)
    }

    func testDroppingOnAnEdgeSplits() throws {
        let l = try XCTUnwrap(standard.dropping(from: "bab", tab: 3, to: "bb", zone: .top))
        XCTAssertEqual(l.area(at: "bab")?.tabs, [.screens, .seatMap, .audio])
        XCTAssertEqual(l.area(at: "bba")?.tabs, [.debug])
        XCTAssertEqual(l.area(at: "bbb")?.tabs, [.properties, .setup, .guide])
        // Onto its own area: only when something stays behind.
        XCTAssertEqual(standard.dropping(from: "a", tab: 1, to: "a", zone: .bottom)?.area(at: "ab")?.tabs, [.footage])
        let one = try XCTUnwrap(standard.dropping(from: "a", tab: 1, to: "bb", zone: .tab))
        XCTAssertNil(one.dropping(from: "a", tab: 0, to: "a", zone: .bottom))
        // The last tab of an area leaves: the area goes.
        let gone = try XCTUnwrap(one.dropping(from: "a", tab: 0, to: "bab", zone: .left))
        XCTAssertEqual(gone.root.areas().filter { $0.area.tabs == [.layers] }.count, 1)
        XCTAssertEqual(gone.root.areas().count, 4)
    }

    func testThePanelMenu() throws {
        XCTAssertEqual(standard.showing(.audio, at: "a")?.area(at: "a")?.tabs, [.audio, .footage])
        XCTAssertEqual(standard.showing(.footage, at: "a")?.area(at: "a")?.active, 1)
        XCTAssertEqual(standard.showing(.slice, at: "baa")?.area(at: "baa"), LayoutArea(tabs: [.preview, .slice], active: 1))
        XCTAssertNil(standard.showing(.preview, at: "a"))
        XCTAssertEqual(standard.adding(.debug, to: "a")?.area(at: "a")?.tabs, [.layers, .footage, .debug])
    }

    func testMaximizingAndBack() throws {
        let name = "LayoutEditTests.\(UUID().uuidString)"
        let d = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { d.removePersistentDomain(forName: name) }
        let store = LayoutStore(defaults: d)
        _ = store.current(width: 1400, height: 800)
        store.adopt()
        store.hovered = "bb"
        store.toggleMaximized()
        XCTAssertEqual(store.maximized, "bb")
        store.toggleMaximized()
        XCTAssertNil(store.maximized)
        store.toggleMaximized("a")
        store.change { $0.dividing("a", axis: .v, share: 0.5, newFirst: false, kind: .audio) }
        XCTAssertNil(store.maximized)   // the tree changed shape
    }

    /// Whatever corner drags and edge drops are done, the tree stays sound and savable.
    func testRandomPointerOperations() {
        var seed: UInt64 = 3
        func random(_ n: Int) -> Int {
            seed = seed &* 6364136223846793005 &+ 1442695040888963407
            return Int((seed >> 33) % UInt64(n))
        }
        var done = [0, 0, 0, 0]
        for _ in 0..<300 {
            var l = standard
            for _ in 0..<60 {
                let d = l.drawn(width: 1400, height: 800)
                let shown = d.areas.filter { !$0.hidden }
                let from = shown[random(shown.count)].path
                let point = (x: Double(random(1400)), y: Double(random(800)))
                var next: PanelLayout?
                var kind = 0
                if random(2) == 0 {
                    let r = d.areas.first { $0.path == from }!.rect
                    if let a = l.cornerAction(from: from, corner: LayoutCorner.allCases[random(4)], start: (r.x, r.y), point: point,
                                              swapping: random(4) == 0, areas: d.areas) {
                        switch a { case .split: kind = 0; case .join: kind = 1; case .swap: kind = 2 }
                        next = l.applying(a)
                        XCTAssertNotNil(next, "\(a) on \(l)")
                    }
                } else {
                    let to = shown[random(shown.count)]
                    kind = 3
                    next = l.dropping(from: from, tab: random(3), to: to.path,
                                      zone: DropZone.at(x: point.x.truncatingRemainder(dividingBy: max(to.rect.width, 1)) + to.rect.x,
                                                        y: point.y.truncatingRemainder(dividingBy: max(to.rect.height, 1)) + to.rect.y, in: to.rect))
                }
                guard let next else { continue }
                done[kind] += 1
                l = next
                XCTAssertEqual(PanelLayout.parse(l.jsonObject), l)
                XCTAssertEqual(l.root.areas().flatMap { $0.area.tabs }.filter { $0 == .preview }.count, 1)
                XCTAssertLessThanOrEqual(l.root.areas().count, PanelLayout.mostAreas)
            }
        }
        XCTAssertTrue(done.allSatisfy { $0 > 20 }, "every kind of operation happened: \(done)")
    }
}
