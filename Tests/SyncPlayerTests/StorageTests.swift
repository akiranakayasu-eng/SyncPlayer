import XCTest
@testable import SyncPlayer

final class StorageTests: XCTestCase {
    private var dir: URL!
    override func setUpWithError() throws {
        dir = FileManager.default.temporaryDirectory.appendingPathComponent("storage-" + UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    }
    override func tearDownWithError() throws { try? FileManager.default.removeItem(at: dir) }

    private func put(_ path: String, _ text: String) throws {
        let u = dir.appendingPathComponent(path)
        try FileManager.default.createDirectory(at: u.deletingLastPathComponent(), withIntermediateDirectories: true)
        try text.write(to: u, atomically: true, encoding: .utf8)
    }
    private func get(_ path: String) -> String? { try? String(contentsOf: dir.appendingPathComponent(path), encoding: .utf8) }

    // S-17 A chosen folder is used only while it is there.
    func testResolveBase() throws {
        let std = dir.appendingPathComponent("std")
        let there = dir.appendingPathComponent("mine")
        try FileManager.default.createDirectory(at: there, withIntermediateDirectories: true)
        XCTAssertEqual(ShowStore.resolveBase(custom: nil, standard: std), std)
        XCTAssertEqual(ShowStore.resolveBase(custom: "", standard: std), std)
        XCTAssertEqual(ShowStore.resolveBase(custom: there.path, standard: std).path, there.path)
        let gone = dir.appendingPathComponent("unplugged").path
        XCTAssertEqual(ShowStore.resolveBase(custom: gone, standard: std), std)
        XCTAssertFalse(FileManager.default.fileExists(atPath: gone), "a missing folder is not made")
    }

    // S-18 Changing the folder copies the app's files, deletes nothing and overwrites nothing.
    func testCopyData() throws {
        try put("old/current.syncshow", "now")
        try put("old/backups/a.syncshow", "old a")
        try put("old/backups/b.syncshow", "old b")
        try put("old/received/r.syncshow", "r")
        try put("old/someone-else.txt", "x")
        try put("new/current.syncshow", "theirs")
        try put("new/backups/a.syncshow", "new a")
        try ShowStore.copyData(from: dir.appendingPathComponent("old"), to: dir.appendingPathComponent("new"))
        XCTAssertEqual(get("new/current.syncshow"), "now")
        XCTAssertEqual(get("new/current.before-switch.syncshow"), "theirs")
        XCTAssertEqual(get("new/backups/a.syncshow"), "new a")
        XCTAssertEqual(get("new/backups/b.syncshow"), "old b")
        XCTAssertEqual(get("new/received/r.syncshow"), "r")
        XCTAssertNil(get("new/someone-else.txt"), "only the app's own files")
        XCTAssertEqual(get("old/current.syncshow"), "now")
        XCTAssertEqual(get("old/backups/a.syncshow"), "old a")
    }

    // S-19 A folder inside or around the current one is refused.
    func testNested() {
        let a = dir.appendingPathComponent("a")
        XCTAssertTrue(ShowStore.nested(a, a.appendingPathComponent("b")))
        XCTAssertTrue(ShowStore.nested(a.appendingPathComponent("b"), a))
        XCTAssertFalse(ShowStore.nested(a, a))
        XCTAssertFalse(ShowStore.nested(a, dir.appendingPathComponent("ab")))
    }
}
