import XCTest
@testable import SyncPlayer

/// #386 Fit / Fill / Centre and #387 Flip.
final class LayerFitTests: XCTestCase {
    let view = 16.0 / 9.0

    func size(_ s: DisplaySettings, video: Double) -> (w: Double, h: Double) {
        let b = Warp.placedBox(s, viewAspect: view, videoAspect: video)!
        return (b.w, b.h)
    }

    // 16:9 in 16:9: Fit and Fill are both the whole Screen.
    func testSameAspect() {
        let s = DisplaySettings()
        for a in [PlaceAction.fit, .fill] {
            let t = Warp.fitted(s, a, viewAspect: view, videoAspect: view)
            XCTAssertEqual(t.scale, 1, accuracy: 1e-9)
            XCTAssertEqual(t.posX, 0, accuracy: 1e-9); XCTAssertEqual(t.posY, 0, accuracy: 1e-9)
        }
    }

    // 4:3: Fit keeps the height (pillarbox), Fill widens until the width covers the Screen.
    func testFourByThree() {
        var s = DisplaySettings(); s.scale = 0.4; s.posX = 0.2; s.posY = -0.1
        let fit = Warp.fitted(s, .fit, viewAspect: view, videoAspect: 4.0 / 3)
        let sf = size(fit, video: 4.0 / 3)
        XCTAssertEqual(sf.h, 1, accuracy: 1e-9); XCTAssertLessThanOrEqual(sf.w, 1 + 1e-9)
        let fill = Warp.fitted(s, .fill, viewAspect: view, videoAspect: 4.0 / 3)
        let sl = size(fill, video: 4.0 / 3)
        XCTAssertEqual(sl.w, 1, accuracy: 1e-9); XCTAssertGreaterThanOrEqual(sl.h, 1 - 1e-9)
        XCTAssertEqual(fill.scale, 4.0 / 3, accuracy: 1e-9)
        let mid = Warp.placedBox(fill, viewAspect: view, videoAspect: 4.0 / 3)!.mid
        XCTAssertEqual(mid.x, 0.5, accuracy: 1e-9); XCTAssertEqual(mid.y, 0.5, accuracy: 1e-9)
    }

    // A tall (portrait) movie: Fit by height, Fill by width.
    func testPortrait() {
        let s = DisplaySettings()
        let fit = Warp.fitted(s, .fit, viewAspect: view, videoAspect: 9.0 / 16)
        XCTAssertEqual(size(fit, video: 9.0 / 16).h, 1, accuracy: 1e-9)
        let fill = Warp.fitted(s, .fill, viewAspect: view, videoAspect: 9.0 / 16)
        XCTAssertEqual(size(fill, video: 9.0 / 16).w, 1, accuracy: 1e-9)
    }

    // Centre moves the middle to the Screen's middle and leaves the size.
    func testCentre() {
        var s = DisplaySettings(); s.scale = 0.5; s.posX = 0.3; s.posY = 0.2
        let t = Warp.fitted(s, .centre, viewAspect: view, videoAspect: view)
        XCTAssertEqual(t.scale, 0.5, accuracy: 1e-12)
        XCTAssertEqual(t.posX, 0, accuracy: 1e-9); XCTAssertEqual(t.posY, 0, accuracy: 1e-9)
    }

    // Corners are kept by Fit / Fill / Centre.
    func testCornersKept() {
        var s = DisplaySettings(); s.corners = [0.1, 0.1, 0.9, 0.2, 0.8, 0.9, 0.2, 0.8]
        let t = Warp.fitted(s, .fit, viewAspect: view, videoAspect: view)
        XCTAssertEqual(t.corners, s.corners)
    }

    // Flip twice restores the corners; one flip reverses the order of the x positions.
    func testFlip() {
        let s = DisplaySettings()
        let before = Warp.placedCorners(s, viewAspect: view, videoAspect: view)
        let h = Warp.flipped(s, horizontal: true, viewAspect: view, videoAspect: view)
        let after = Warp.placedCorners(h, viewAspect: view, videoAspect: view)
        XCTAssertEqual(after[0].x, before[1].x, accuracy: 1e-12)
        XCTAssertEqual(after[1].x, before[0].x, accuracy: 1e-12)
        XCTAssertEqual(after[0].y, before[0].y, accuracy: 1e-12)
        let back = Warp.flipped(h, horizontal: true, viewAspect: view, videoAspect: view)
        let again = Warp.placedCorners(back, viewAspect: view, videoAspect: view)
        for k in 0..<4 { XCTAssertEqual(again[k].x, before[k].x, accuracy: 1e-12); XCTAssertEqual(again[k].y, before[k].y, accuracy: 1e-12) }
        let v = Warp.placedCorners(Warp.flipped(s, horizontal: false, viewAspect: view, videoAspect: view), viewAspect: view, videoAspect: view)
        XCTAssertEqual(v[0].y, before[3].y, accuracy: 1e-12)
        XCTAssertEqual(v[0].x, before[0].x, accuracy: 1e-12)
    }
}
