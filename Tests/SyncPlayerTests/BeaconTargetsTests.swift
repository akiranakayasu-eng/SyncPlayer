import XCTest
@testable import SyncPlayer

final class BeaconTargetsTests: XCTestCase {
    func testTheDefaultAlsoGoesToEveryInterface() {
        let h = Master.beaconHosts(broadcast: "255.255.255.255", extra: ["10.0.0.5"],
                                   interfaces: ["192.168.188.255", "192.168.2.255"])
        XCTAssertEqual(h, ["255.255.255.255", "127.0.0.1", "10.0.0.5", "192.168.188.255", "192.168.2.255"])
    }

    func testANamedBroadcastAddressIsTheOnlyNetworkUsed() {
        let h = Master.beaconHosts(broadcast: "127.0.0.1", extra: ["192.168.2.2"],
                                   interfaces: ["192.168.188.255", "192.168.2.255"])
        XCTAssertEqual(h, ["127.0.0.1", "127.0.0.1", "192.168.2.2"])
    }

    func testAnInterfaceAddressAlreadyListedIsNotSentTwice() {
        let h = Master.beaconHosts(broadcast: "255.255.255.255", extra: ["192.168.2.255"],
                                   interfaces: ["192.168.2.255"])
        XCTAssertEqual(h, ["255.255.255.255", "127.0.0.1", "192.168.2.255"])
    }
}
