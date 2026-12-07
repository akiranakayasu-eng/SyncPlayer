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
