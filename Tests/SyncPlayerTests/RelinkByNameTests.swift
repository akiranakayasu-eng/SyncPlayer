import XCTest
@testable import SyncPlayer

/// #480: movies that are gone are matched by file name (bundled samples, practice folder, show folder) before the picker.
final class RelinkByNameTests: XCTestCase {
    func tempDir() throws -> URL {
        let d = FileManager.default.temporaryDirectory.appendingPathComponent("sp-relink-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        addTeardownBlock { try? FileManager.default.removeItem(at: d) }
        return d
    }

    // A clip with a bundled sample's name, at a path that does not exist, is matched without a window; others stay.
    func testBundledSampleMatchedByName() throws {
        let bundled = try tempDir(), into = try tempDir()
        try Data("x".utf8).write(to: bundled.appendingPathComponent("runway01_ball.mp4"))
        let s = Show.make(paths: ["/nowhere/runway01_ball.mp4", "/nowhere/mine.mov"])
        let r = Practice.relinkByName(s, bundled: bundled, into: into)
        XCTAssertEqual(r.count, 1)
        XCTAssertEqual(r.show.clips[0].path, into.appendingPathComponent("runway01_ball.mp4").path)
        XCTAssertTrue(FileManager.default.fileExists(atPath: r.show.clips[0].path))
        XCTAssertEqual(r.show.clips[1].path, "/nowhere/mine.mov", "no match: stays, the picker asks for it")
    }

    // The show file's folder is searched before the bundled samples.
    func testShowFolderWins() throws {
        let bundled = try tempDir(), into = try tempDir(), folder = try tempDir()
        try Data("a".utf8).write(to: bundled.appendingPathComponent("m.mp4"))
        try Data("b".utf8).write(to: folder.appendingPathComponent("m.mp4"))
        let s = Show.make(paths: ["/nowhere/m.mp4"])
        let r = Practice.relinkByName(s, folders: [folder], bundled: bundled, into: into)
        XCTAssertEqual(r.count, 1)
        XCTAssertEqual(r.show.clips[0].path, folder.appendingPathComponent("m.mp4").path)
    }

    // Nothing matches: nothing changes.
    func testNoMatchChangesNothing() throws {
        let bundled = try tempDir(), into = try tempDir()
        let s = Show.make(paths: ["/nowhere/a.mov"])
        let r = Practice.relinkByName(s, bundled: bundled, into: into)
        XCTAssertEqual(r.count, 0)
        XCTAssertEqual(r.show.clips[0].path, "/nowhere/a.mov")
    }
}
