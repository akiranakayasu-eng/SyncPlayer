import XCTest
@testable import SyncPlayer

/// The Preview's transform frame: corner = proportional scale about the opposite corner, edge handle
/// = one-sided stretch, grid / object snapping (Akira 2026-12-07).
final class FrameDragTests: XCTestCase {
    private func make(_ look: DisplaySettings) -> (EditOverlay, () -> DisplaySettings) {
        var cur = look
        let ov = EditOverlay(frame: NSRect(x: 0, y: 0, width: 1600, height: 900))
        ov.alwaysTransform = true
        ov.settings = { cur }
        ov.aspects = { (16.0 / 9.0, 16.0 / 9.0) }
        ov.onChange = { cur = $0 }
        return (ov, { cur })
    }
    private func placed(_ s: DisplaySettings) -> [SIMD2<Double>] {
        Warp.placedCorners(s, viewAspect: 16.0 / 9.0, videoAspect: 16.0 / 9.0)
    }

    func testFrameHasCornersAndEdgeMiddles() {
        let (ov, _) = make(DisplaySettings())
        XCTAssertTrue(ov.isFrame)
        XCTAssertEqual(ov.handles().count, 8)
        let h = ov.handles()
        XCTAssertEqual(h[4].x, (h[0].x + h[1].x) / 2, accuracy: 1e-9)
    }

    func testCornerScalesAboutOppositeCornerAndKeepsProportions() {
        var look = DisplaySettings(); look.scale = 0.5
        let (ov, get) = make(look)
        let before = placed(get())
        let o = NSPoint(x: before[0].x * 1600, y: before[0].y * 900)
        let h = NSPoint(x: before[2].x * 1600, y: before[2].y * 900)
        let d0 = Double(hypot(h.x - o.x, h.y - o.y))
        // Drag the far corner so that it is 1.6 times as far from the held corner.
        let to = NSPoint(x: o.x + (h.x - o.x) * 1.6, y: o.y + (h.y - o.y) * 1.6)
        ov.fit(anchor: o, look: 0.5, dist0: d0, to: to)
        let after = placed(get())
        XCTAssertEqual(get().scale, 0.8, accuracy: 1e-6)
        XCTAssertEqual(after[0].x, before[0].x, accuracy: 1e-6)   // the held corner did not move
        XCTAssertEqual(after[0].y, before[0].y, accuracy: 1e-6)
        let wb = (before[1].x - before[0].x) * 1600, hb = (before[3].y - before[0].y) * 900
        let wa = (after[1].x - after[0].x) * 1600, ha = (after[3].y - after[0].y) * 900
        XCTAssertEqual(wa / ha, wb / hb, accuracy: 1e-6)          // proportions kept
        XCTAssertEqual(wa / wb, 1.6, accuracy: 1e-6)
        XCTAssertNil(get().corners)                               // no corner-pin was made
    }

    func testEdgeStretchesOneSideOnly() {
        let (ov, get) = make(DisplaySettings())
        let before = placed(get())
        ov.stretchEdge(1, by: SIMD2(100, 0))   // the right edge (corners 1–2), 100 px to the right
        let after = placed(get())
        XCTAssertEqual(after[0].x, before[0].x, accuracy: 1e-9)
        XCTAssertEqual(after[3].x, before[3].x, accuracy: 1e-9)
        XCTAssertEqual(after[1].x, before[1].x + 100.0 / 1600, accuracy: 1e-6)
        XCTAssertEqual(after[2].x, before[2].x + 100.0 / 1600, accuracy: 1e-6)
        XCTAssertEqual(after[1].y, before[1].y, accuracy: 1e-9)
    }

    func testGridAndObjectSnap() {
        let (ov, _) = make(DisplaySettings())
        ov.gridOn = { true }; ov.gridStep = { 0.1 }; ov.snapGrid = { true }
        // 3 px from the grid line at x = 0.3 (1600 px wide: 0.3 is 480 px).
        let s = ov.snapShift([0.3 + 3.0 / 1600], horizontal: true)
        XCTAssertEqual(s?.shift ?? 9, -3.0 / 1600, accuracy: 1e-9)
        XCTAssertNil(ov.snapShift([0.3 + 20.0 / 1600], horizontal: true))
        ov.snapGrid = { false }
        XCTAssertNil(ov.snapShift([0.3 + 3.0 / 1600], horizontal: true))
        ov.snapObjects = { true }
        ov.otherBoxes = { [CGRect(x: 0.2, y: 0.2, width: 0.2, height: 0.2)] }
        let o = ov.snapShift([0.3 + 2.0 / 1600], horizontal: true)   // the other layer's middle
        XCTAssertEqual(o?.guide ?? 9, 0.3, accuracy: 1e-9)
    }
}
