import XCTest
@testable import SyncPlayer

/// #392 a movable pivot for scale and rotation.
final class PivotTests: XCTestCase {
    let view = 16.0 / 9.0

    func corners(_ s: DisplaySettings) -> [SIMD2<Double>] {
        Warp.placedCorners(s, viewAspect: view, videoAspect: view)
    }

    // Moving the pivot never moves the picture, whatever scale and turn it has.
    func testMovingPivotKeepsPicture() {
        var s = DisplaySettings(); s.scale = 0.6; s.rotation = 30; s.posX = 0.1; s.posY = -0.05
        let before = corners(s)
        let t = Warp.withPivot(s, SIMD2(0.9, 0.2), viewAspect: view, videoAspect: view)
        XCTAssertEqual(t.pivot?.count, 2)
        for (a, b) in zip(before, corners(t)) {
            XCTAssertEqual(a.x, b.x, accuracy: 1e-9); XCTAssertEqual(a.y, b.y, accuracy: 1e-9)
        }
        let back = Warp.withPivot(t, nil, viewAspect: view, videoAspect: view)
        XCTAssertNil(back.pivot)
        for (a, b) in zip(before, corners(back)) {
            XCTAssertEqual(a.x, b.x, accuracy: 1e-9); XCTAssertEqual(a.y, b.y, accuracy: 1e-9)
        }
    }

    // Turning about a moved pivot keeps that point of the picture where it is.
    func testRotationKeepsPivotFixed() {
        var s = DisplaySettings()
        s = Warp.withPivot(s, SIMD2(1, 1), viewAspect: view, videoAspect: view)
        let corner = corners(s)[2]
        s.rotation = 45; s.scale = 0.5
        let t = Warp.withPivot(s, SIMD2(1, 1), viewAspect: view, videoAspect: view)
        XCTAssertEqual(t.rotation, 45)
        XCTAssertEqual(corners(s)[2].x, corner.x, accuracy: 1e-9)
        XCTAssertEqual(corners(s)[2].y, corner.y, accuracy: 1e-9)
    }

    // No pivot = the middle, as before; an old file reads as no pivot, and it is written only when set.
    func testDefaultAndCoding() throws {
        let s = DisplaySettings()
        XCTAssertNil(s.pivot)
        let json = String(data: try JSONEncoder().encode(s), encoding: .utf8)!
        XCTAssertFalse(json.contains("pivot"))
        let old = try JSONDecoder().decode(DisplaySettings.self, from: Data("{}".utf8))
        XCTAssertNil(old.pivot)
        var p = s; p.pivot = [0.25, 0.75]
        let back = try JSONDecoder().decode(DisplaySettings.self, from: try JSONEncoder().encode(p))
        XCTAssertEqual(back.pivot ?? [], [0.25, 0.75])
        let bad = Data("{\"pivot\":[1]}".utf8)
        XCTAssertNil(try JSONDecoder().decode(DisplaySettings.self, from: bad).pivot)
    }

    // The point under the pointer becomes the pivot.
    func testPictureUV() {
        var s = DisplaySettings(); s.scale = 0.5; s.posX = 0.1
        let uv = Warp.pictureUV(at: SIMD2(0.5, 0.5), s, viewAspect: view, videoAspect: view)
        XCTAssertNotNil(uv)
        let t = Warp.withPivot(s, uv, viewAspect: view, videoAspect: view)
        let P = Warp.place(t, viewAspect: view, videoAspect: view)
        XCTAssertEqual((P.c + P.pos).x, 0.5, accuracy: 1e-6)
        XCTAssertEqual((P.c + P.pos).y, 0.5, accuracy: 1e-6)
    }
}
