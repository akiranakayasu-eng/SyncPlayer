import XCTest
@testable import SyncPlayer

/// #382 Rulers and guide lines: the guide set, its storage and the snapping to it.
final class GuideTests: XCTestCase {
    func testAddMoveRemove() {
        var g = Guides()
        g.add(vertical: true, at: 0.25)
        g.add(vertical: false, at: 0.5)
        g.add(vertical: true, at: 1.7)         // kept inside the Screen
        XCTAssertEqual(g.v, [0.25, 1.0])
        XCTAssertEqual(g.h, [0.5])
        g.move(vertical: true, index: 0, to: 0.4)
        XCTAssertEqual(g.v[0], 0.4, accuracy: 1e-12)
        g.move(vertical: false, index: 3, to: 0.1)   // no such guide: nothing happens
        XCTAssertEqual(g.h, [0.5])
        g.remove(vertical: true, index: 1)
        XCTAssertEqual(g.v, [0.4])
        g.remove(vertical: false, index: 0)
        XCTAssertTrue(g.h.isEmpty)
    }

    func testNearestWithinTolerance() {
        XCTAssertEqual(Guides.nearest([0.1, 0.5, 0.52], to: 0.51, tol: 0.015), 1)
        XCTAssertNil(Guides.nearest([0.1, 0.5], to: 0.3, tol: 0.01))
    }

    func testPercentText() {
        XCTAssertEqual(Guides.percentText(0.25), "25")
        XCTAssertEqual(Guides.percentText(0.3333), "33.33")
        XCTAssertEqual(Guides.fraction(fromPercent: " 40 % "), 0.4)
        XCTAssertEqual(Guides.fraction(fromPercent: "150"), 1.0)
        XCTAssertNil(Guides.fraction(fromPercent: "abc"))
    }

    func testKeptPerScreenAndNotInTheShow() throws {
        let suite = UserDefaults(suiteName: "guide-tests-\(UUID().uuidString)")!
        var g = Guides(); g.add(vertical: true, at: 0.3); g.add(vertical: false, at: 0.7)
        Guides.save(g, for: "outA", defaults: suite)
        XCTAssertEqual(Guides.load("outA", defaults: suite), g)
        XCTAssertEqual(Guides.load("outB", defaults: suite), Guides(), "another Screen has its own guides")
        Guides.save(Guides(), for: "outA", defaults: suite)
        XCTAssertEqual(Guides.load("outA", defaults: suite), Guides(), "no guides: nothing is kept")
        // The show file has no place for them.
        let show = String(decoding: try JSONEncoder().encode(Fixtures.richShow()), as: UTF8.self)
        XCTAssertFalse(show.contains("guide"))
    }

    // Snapping goes to a guide within 6 px while the rulers are on, and not when the snap switch is off.
    func testSnapToGuide() {
        let ov = EditOverlay(frame: NSRect(x: 0, y: 0, width: 600, height: 400))
        ov.gridOn = { false }; ov.snapGrid = { false }; ov.otherBoxes = { [] }
        var g = Guides(); g.add(vertical: true, at: 0.3); g.add(vertical: false, at: 0.8)
        ov.guideLines = { g }
        ov.rulersOn = { true }
        ov.snapObjects = { true }
        let x = ov.snapShift([0.3 + 0.005], horizontal: true)      // 3 px away of 600
        XCTAssertEqual(x?.shift ?? 9, -0.005, accuracy: 1e-9)
        XCTAssertNil(ov.snapShift([0.3 + 0.02], horizontal: true), "12 px away: no snap")
        let y = ov.snapShift([0.8 - 0.01], horizontal: false)       // 4 px away of 400
        XCTAssertEqual(y?.shift ?? 9, 0.01, accuracy: 1e-9)
        ov.snapObjects = { false }
        XCTAssertNil(ov.snapShift([0.3 + 0.005], horizontal: true), "the snap switch is off")
        ov.snapObjects = { true }; ov.rulersOn = { false }
        XCTAssertNil(ov.snapShift([0.3 + 0.005], horizontal: true), "guides are hidden with the rulers")
    }
}
