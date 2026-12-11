import XCTest
@testable import SyncPlayer

/// #383 Composition guides: the numbers.
final class OverlayGuideTests: XCTestCase {
    func testThirdsAreAThirdAndTwoThirds() {
        XCTAssertEqual(OverlayGuides.thirds.count, 2)
        XCTAssertEqual(OverlayGuides.thirds[0], 1.0 / 3.0, accuracy: 1e-12)
        XCTAssertEqual(OverlayGuides.thirds[1], 2.0 / 3.0, accuracy: 1e-12)
    }

    func testSafeFramesAreCentredAt93And90Percent() {
        let a = OverlayGuides.safeFrame(percent: OverlayGuides.actionSafe)
        XCTAssertEqual(Double(a.width), 0.93, accuracy: 1e-12)
        XCTAssertEqual(Double(a.height), 0.93, accuracy: 1e-12)
        XCTAssertEqual(Double(a.midX), 0.5, accuracy: 1e-12)
        XCTAssertEqual(Double(a.midY), 0.5, accuracy: 1e-12)
        let t = OverlayGuides.safeFrame(percent: OverlayGuides.titleSafe)
        XCTAssertEqual(Double(t.minX), 0.05, accuracy: 1e-12)
        XCTAssertEqual(Double(t.width), 0.90, accuracy: 1e-12)
    }

    // The overlay's snapping goes to the thirds only while they are shown.
    func testSnapGoesToThirdsOnlyWhileShown() {
        let ov = EditOverlay(frame: NSRect(x: 0, y: 0, width: 600, height: 400))
        ov.snapObjects = { true }
        ov.snapGrid = { false }
        ov.gridOn = { false }
        ov.otherBoxes = { [] }
        ov.overlayGuides = { (false, false, false) }
        XCTAssertNil(ov.snapShift([1.0 / 3.0 + 0.002], horizontal: true))
        ov.overlayGuides = { (false, true, false) }
        let sh = ov.snapShift([1.0 / 3.0 + 0.002], horizontal: true)
        XCTAssertEqual(sh?.shift ?? 9, -0.002, accuracy: 1e-9)
        XCTAssertEqual(sh?.guide ?? 9, 1.0 / 3.0, accuracy: 1e-9)
    }
}
