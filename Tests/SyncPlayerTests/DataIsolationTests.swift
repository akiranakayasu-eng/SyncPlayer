import XCTest
@testable import SyncPlayer

/// A test run must never write this Mac's own show (2026-12-09: current.syncshow was replaced by fixture data).
final class DataIsolationTests: XCTestCase {
    func testTestsUseTheirOwnFolder() throws {
        let real = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/SyncPlayer").path
        for u in [ShowStore.base, ShowStore.standardBase, ShowStore.currentURL, Relaunch.supportDir, Relaunch.markerURL, Practice.dir] {
            XCTAssertFalse(u.standardizedFileURL.path.hasPrefix(real), "\(u.path) is in the real data folder")
        }
        XCTAssertNotNil(ShowStore.isolated)
        // The folder chosen in File ▸ Storage Location (a UserDefaults entry) does not move it either.
        UserDefaults.standard.set(NSHomeDirectory(), forKey: ShowStore.dataFolderKey)
        defer { UserDefaults.standard.removeObject(forKey: ShowStore.dataFolderKey) }
        XCTAssertEqual(ShowStore.base, ShowStore.isolated)
    }
    func testReopenSettingLeavesTheLaunchAgentAlone() {
        XCTAssertFalse(Relaunch.apply(true))
    }
}
