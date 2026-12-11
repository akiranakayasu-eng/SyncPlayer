import XCTest
@testable import SyncPlayer

/// #391 Crop frame: what dragging a handle does to the four crop values.
final class CropEditTests: XCTestCase {
    let A = 16.0 / 9.0

    // The left edge dragged to 20 % of the picture: cropL = 0.2, the others stay.
    func testLeftEdge() {
        let t = CropEdit.apply(handle: 7, uv: SIMD2(0.2, 0.5), start: DisplaySettings(), keepRatio: false, fromCentre: false, videoAspect: A)
        XCTAssertEqual(t.cropL, 0.2, accuracy: 1e-12)
        XCTAssertEqual(t.cropR, 0, accuracy: 1e-12)
        XCTAssertEqual(t.cropT, 0, accuracy: 1e-12)
        XCTAssertEqual(t.cropB, 0, accuracy: 1e-12)
    }

    // The right edge dragged inward: cropR is what is left of the picture to its right.
    func testRightEdgeAndTopEdge() {
        var s = DisplaySettings(); s.cropL = 0.1
        let r = CropEdit.apply(handle: 5, uv: SIMD2(0.7, 0.5), start: s, keepRatio: false, fromCentre: false, videoAspect: A)
        XCTAssertEqual(r.cropR, 0.3, accuracy: 1e-12)
        XCTAssertEqual(r.cropL, 0.1, accuracy: 1e-12)
        let t = CropEdit.apply(handle: 6, uv: SIMD2(0.5, 0.9), start: s, keepRatio: false, fromCentre: false, videoAspect: A)
        XCTAssertEqual(t.cropT, 0.1, accuracy: 1e-12)
    }

    // A corner moves its two sides.
    func testCorner() {
        let t = CropEdit.apply(handle: 0, uv: SIMD2(0.25, 0.1), start: DisplaySettings(), keepRatio: false, fromCentre: false, videoAspect: A)
        XCTAssertEqual(t.cropL, 0.25, accuracy: 1e-12)
        XCTAssertEqual(t.cropB, 0.1, accuracy: 1e-12)
        XCTAssertEqual(t.cropR, 0, accuracy: 1e-12)
        XCTAssertEqual(t.cropT, 0, accuracy: 1e-12)
    }

    // ⇧ on a corner: the visible part keeps its shape.
    func testShiftKeepsTheShape() {
        let s = DisplaySettings()
        let t = CropEdit.apply(handle: 0, uv: SIMD2(0.25, 0.1), start: s, keepRatio: true, fromCentre: false, videoAspect: A)
        let w0 = (1 - s.cropL - s.cropR) * A, h0 = 1 - s.cropT - s.cropB
        let w1 = (1 - t.cropL - t.cropR) * A, h1 = 1 - t.cropT - t.cropB
        XCTAssertEqual(w1 / h1, w0 / h0, accuracy: 1e-9)
        XCTAssertEqual(t.cropL, 0.25, accuracy: 1e-12)
    }

    // ⌥: the opposite side moves the same way about the middle.
    func testFromCentre() {
        let t = CropEdit.apply(handle: 7, uv: SIMD2(0.2, 0.5), start: DisplaySettings(), keepRatio: false, fromCentre: true, videoAspect: A)
        XCTAssertEqual(t.cropL, 0.2, accuracy: 1e-12)
        XCTAssertEqual(t.cropR, 0.2, accuracy: 1e-12)
    }

    // A crop stays inside 0…0.5 and leaves some of the picture.
    func testLimits() {
        let a = CropEdit.apply(handle: 7, uv: SIMD2(-0.3, 0.5), start: DisplaySettings(), keepRatio: false, fromCentre: false, videoAspect: A)
        XCTAssertEqual(a.cropL, 0, accuracy: 1e-12)
        let b = CropEdit.apply(handle: 7, uv: SIMD2(0.9, 0.5), start: DisplaySettings(), keepRatio: false, fromCentre: false, videoAspect: A)
        XCTAssertEqual(b.cropL, 0.5, accuracy: 1e-12)
        var s = DisplaySettings(); s.cropR = 0.5
        let c = CropEdit.apply(handle: 7, uv: SIMD2(0.9, 0.5), start: s, keepRatio: false, fromCentre: false, videoAspect: A)
        XCTAssertLessThan(c.cropL + c.cropR, 0.98 + 1e-9)
    }

    // The handles sit on the crop's corners and edge middles.
    func testHandlePoints() {
        var s = DisplaySettings(); s.cropL = 0.2; s.cropR = 0.1; s.cropB = 0.1; s.cropT = 0.3
        let h = CropEdit.handleUV(s)
        XCTAssertEqual(h.count, 8)
        XCTAssertEqual(h[0], SIMD2(0.2, 0.1))
        XCTAssertEqual(h[2].x, 0.9, accuracy: 1e-12); XCTAssertEqual(h[2].y, 0.7, accuracy: 1e-12)
        XCTAssertEqual(h[7].x, 0.2, accuracy: 1e-12); XCTAssertEqual(h[7].y, 0.4, accuracy: 1e-12)
    }
}
