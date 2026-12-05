import XCTest
@testable import SyncPlayer

final class RelaunchTests: XCTestCase {
    // U-11 The reopen check leaves an intentional end alone and opens the app after a crash.
    func testScriptChecksMarkerThenProcessThenOpens() {
        let s = Relaunch.script(appPath: "/Applications/SyncPlayer 0.4.0.app", marker: "/tmp/m")
        XCTAssertTrue(s.hasPrefix("[ -e '/tmp/m' ] && exit 0;"))
        XCTAssertTrue(s.contains("pgrep -x SyncPlayer"))
        XCTAssertTrue(s.hasSuffix("open '/Applications/SyncPlayer 0.4.0.app'"))
    }
    func testPlistIsEscapedAndPeriodic() {
        let p = Relaunch.plist(appPath: "/A/S.app", marker: "/tmp/m")
        XCTAssertTrue(p.contains("<key>StartInterval</key><integer>20</integer>"))
        XCTAssertTrue(p.contains("&amp;&amp;"))
        XCTAssertFalse(p.contains("&& exit"))
        XCTAssertNotNil(try? PropertyListSerialization.propertyList(from: Data(p.utf8), options: [], format: nil))
    }
    func testMarkerWrittenOnPurposeAndCleared() {
        Relaunch.writeMarker()
        XCTAssertTrue(FileManager.default.fileExists(atPath: Relaunch.markerURL.path))
        Relaunch.clearMarker()
        XCTAssertFalse(FileManager.default.fileExists(atPath: Relaunch.markerURL.path))
    }
}
