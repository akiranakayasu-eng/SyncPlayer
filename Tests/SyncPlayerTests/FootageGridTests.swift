import XCTest
@testable import SyncPlayer

final class FootageGridTests: XCTestCase {
    func testColumnsFollowSizeAndWidth() {
        XCTAssertGreaterThanOrEqual(FootageGrid.columns(width: 280, size: 56), 4)
        XCTAssertEqual(FootageGrid.columns(width: 280, size: 200), 1)
        XCTAssertEqual(FootageGrid.columns(width: 0, size: 96), 1)
        // sizes outside the range are held inside it
        XCTAssertEqual(FootageGrid.columns(width: 280, size: 10), FootageGrid.columns(width: 280, size: 56))
        XCTAssertEqual(FootageGrid.columns(width: 280, size: 999), FootageGrid.columns(width: 280, size: 200))
    }

    func testRunsKeepFoldersAsHeadings() {
        let a = Clip(id: "a", path: "/a.mp4"), b = Clip(id: "b", path: "/b.mp4"), c = Clip(id: "c", path: "/c.mp4")
        let f = Folder(name: "F")
        let runs = FootageGrid.runs([.clip(a, inFolder: false), .folder(f, 1), .clip(b, inFolder: true), .clip(c, inFolder: true)])
        XCTAssertEqual(runs.count, 3)
        if case .clips(let l, _) = runs[0] { XCTAssertEqual(l.count, 1) } else { XCTFail("first is a run of clips") }
        if case .folder = runs[1] {} else { XCTFail("then the folder heading") }
        if case .clips(let l, let inF) = runs[2] { XCTAssertEqual(l.count, 2); XCTAssertTrue(inF) } else { XCTFail("last is the folder's clips") }
    }

    func testCacheAnswersASecondAsk() {
        let cache = ThumbCache()
        XCTAssertNil(cache.cached("/x.mp4"))
        cache.store(NSImage(size: NSSize(width: 2, height: 2)), "/x.mp4")
        XCTAssertNotNil(cache.cached("/x.mp4"))
    }

    func testDefaultsAreInsideTheRange() {
        XCTAssertTrue(FootageGrid.sizeRange.contains(FootageGrid.defaultSize))
    }
}

final class LayerThumbsTests: XCTestCase {
    func testRowHeightChangesTheListHeight() {
        XCTAssertEqual(LayerThumbs.rowHeight(true), 32)
        XCTAssertEqual(LayerThumbs.rowHeight(false), 28)
        let with = ListLayout.height(rows: 12, max: 12, row: LayerThumbs.rowHeight(true))
        let without = ListLayout.height(rows: 12, max: 12, row: LayerThumbs.rowHeight(false))
        XCTAssertGreaterThan(with, without, "12 rows need more height with thumbnails")
        XCTAssertEqual(with - without, 13 * 4, "one empty row more, 4 pt each")
    }
    func testSettingIsSavedPerMac() {
        let d = UserDefaults.standard
        let old = d.object(forKey: "ui.layers.thumb")
        defer { if let old { d.set(old, forKey: "ui.layers.thumb") } else { d.removeObject(forKey: "ui.layers.thumb") } }
        d.set(false, forKey: "ui.layers.thumb")
        XCTAssertEqual(d.bool(forKey: "ui.layers.thumb"), false)
    }
}

final class GroupTransformTests: XCTestCase {
    private func mid(_ s: DisplaySettings) -> SIMD2<Double> { AppModel.layerMiddle(s, viewAspect: 16.0 / 9.0, videoAspect: 16.0 / 9.0) }
    func testMoveAddsToPosition() {
        let t = AppModel.groupMoved(DisplaySettings(), dx: 0.1, dy: -0.2)
        XCTAssertEqual(t.posX, 0.1, accuracy: 1e-9); XCTAssertEqual(t.posY, -0.2, accuracy: 1e-9)
    }
    func testScaleAboutPointMovesMiddleAwayFromIt() {
        var s = DisplaySettings(); s.posX = 0.1
        let o = SIMD2(0.0, 0.0)
        let m0 = mid(s)
        let t = AppModel.groupScaled(s, f: 2, about: o, viewAspect: 16.0 / 9.0, videoAspect: 16.0 / 9.0)
        let m1 = mid(t)
        XCTAssertEqual(t.scale, s.scale * 2, accuracy: 1e-9)
        XCTAssertEqual(m1.x - o.x, (m0.x - o.x) * 2, accuracy: 1e-6)
        XCTAssertEqual(m1.y - o.y, (m0.y - o.y) * 2, accuracy: 1e-6)
    }
    func testTurnKeepsDistanceAndAddsAngle() {
        var s = DisplaySettings(); s.posX = 0.2; s.rotation = 10
        let a = 16.0 / 9.0, c = SIMD2(0.0, 0.0)
        let m0 = mid(s)
        let t = AppModel.groupTurned(s, deg: 90, about: c, viewAspect: a, videoAspect: a)
        let m1 = mid(t)
        XCTAssertEqual(t.rotation, 100, accuracy: 1e-9)
        XCTAssertEqual(hypot((m1.x - c.x) * a, m1.y - c.y), hypot((m0.x - c.x) * a, m0.y - c.y), accuracy: 1e-6)
    }
}

/// The grid pulldown closed the app: a @Published property that assigns itself in didSet never stopped.
final class GridPercentCrashTests: XCTestCase {
    func testEveryPulldownValueAndOutOfRangeValueIsHeld() {
        let d = UserDefaults.standard
        let old = d.object(forKey: "previewGridPercent")
        defer { if let old { d.set(old, forKey: "previewGridPercent") } else { d.removeObject(forKey: "previewGridPercent") } }
        let m = AppModel(opts: Options(["SyncPlayer"]))
        for v in GridPercentField.choices { m.gridPercent = v; XCTAssertEqual(m.gridPercent, v) }
        m.gridPercent = 999; XCTAssertEqual(m.gridPercent, 50)
        m.gridPercent = -3; XCTAssertEqual(m.gridPercent, 1)
        m.gridPercent = 12.5; XCTAssertEqual(d.double(forKey: "previewGridPercent"), 12.5)
    }
}

final class LayerThumbSizeTests: XCTestCase {
    func testRangeIsHeldAndRowsGrowWithSize() {
        XCTAssertEqual(LayerThumbs.clamp(2), 16); XCTAssertEqual(LayerThumbs.clamp(500), 40)
        XCTAssertEqual(LayerThumbs.width(32), 32 * 16 / 9, accuracy: 1e-9)
        XCTAssertEqual(LayerThumbs.rowHeight(true, size: 24), 32)
        XCTAssertEqual(LayerThumbs.rowHeight(true, size: 40), 48)
        XCTAssertEqual(LayerThumbs.rowHeight(true, size: 16), 28, "never shorter than a plain row")
        XCTAssertEqual(LayerThumbs.rowHeight(false, size: 64), 28)
    }
}
