import XCTest
import Darwin
@testable import SyncPlayer

/// S-14: the master works on anything that gives it a MasterClock (the Mac Transport, later the iOS player),
/// so the iOS app can share Master.swift as it is.
final class MasterTests: XCTestCase {
    final class FakeClock: MasterClock {
        var schedule: Schedule?
        var clockOffset: () -> Double? = { nil }
        var longest = 10.0
        var duration = 10.0
        var position = 2.0
        func timeline(atLocal h: Double) -> Double? { schedule.map { $0.playing ? $0.anchorMedia + max(0, h - $0.anchorHost) : $0.anchorMedia } }
        func currentPosition() -> Double { position }
    }

    /// The previous test's master gives its ports back asynchronously (UDPSocket.close closes the socket in the
    /// read source's cancel handler), so binding them again right away can meet EADDRINUSE: try for up to 2 s.
    private func makeMaster(_ clock: FakeClock) throws -> Master {
        let until = Date().addingTimeInterval(2)
        while true {
            do {
                return try Master(transport: clock, broadcast: "127.0.0.1", extraTargets: [], initial: nil, since: hostNow(),
                                  fileLabel: { "test.mp4" }, loopPolicy: { (true, 0) })
            } catch let e as NSError where e.code == Int(EADDRINUSE) && Date() < until {
                Thread.sleep(forTimeInterval: 0.05)
            }
        }
    }

    /// Sync off (docs/design/sync-onoff-passphrase.md): a master with `networked: false` still plays and jumps on
    /// its own clock, but holds neither the clock port nor the beacon port, so the ports can be bound afterwards.
    func testSyncOffOpensNoPortAndStillPlays() throws {
        let clock = FakeClock()
        let m = try Master(transport: clock, broadcast: "127.0.0.1", extraTargets: [], initial: nil, since: hostNow(),
                           fileLabel: { "test.mp4" }, loopPolicy: { (true, 0) }, networked: false)
        defer { m.stop() }
        XCTAssertFalse(m.networked)
        XCTAssertTrue(m.peers.isEmpty)
        // An exclusive bind (no SO_REUSEPORT) fails if the master held the port.
        // The previous test's master gives its ports back asynchronously: retry for up to 2 s.
        let until = Date().addingTimeInterval(2)
        var bound = false
        while !bound {
            do {
                let a = try UDPSocket(port: Ports.clock)
                let b = try UDPSocket(port: Ports.beacon)
                a.close(); b.close()
                bound = true
            } catch let e as NSError where e.code == Int(EADDRINUSE) && Date() < until {
                Thread.sleep(forTimeInterval: 0.05)
            }
        }
        m.play()
        XCTAssertTrue(m.schedule.playing)
        XCTAssertEqual(clock.schedule, m.schedule, "the player still gets every schedule")
        m.pause()
        m.jump(to: 3)
        XCTAssertEqual(m.schedule.anchorMedia, 3, accuracy: 1e-9)
    }

    func testStartsFromThePlayerAndControlsTheSchedule() throws {
        let clock = FakeClock()
        let m = try makeMaster(clock)
        defer { m.stop() }
        XCTAssertEqual(clock.clockOffset() ?? -1, 0, "the master is the clock")
        XCTAssertEqual(m.schedule.anchorMedia, 2.0, accuracy: 1e-9, "starts where the player is")
        XCTAssertFalse(m.schedule.playing)
        XCTAssertEqual(m.schedule.cycle ?? 0, 10, accuracy: 1e-9, "the common loop is the longest clip")
        let e0 = m.schedule.epoch
        m.play()
        XCTAssertTrue(m.schedule.playing); XCTAssertGreaterThan(m.schedule.epoch, e0)
        XCTAssertEqual(clock.schedule, m.schedule, "the player gets every new schedule")
        m.pause()
        XCTAssertFalse(m.schedule.playing)
        m.jump(to: 23)
        XCTAssertEqual(m.schedule.anchorMedia, 3, accuracy: 1e-9, "a jump past the end wraps by the loop length")
    }

    func testAnswersAPingWithItsClock() throws {
        let m = try makeMaster(FakeClock())
        defer { m.stop() }
        let s = try UDPSocket(port: 0)
        defer { s.close() }
        let got = expectation(description: "pong")
        var pong: Message?
        s.onReceive = { d, _ in
            if let r = Message.decode(d), r.k == "q", pong == nil { pong = r; got.fulfill() }
        }
        s.start(queue: DispatchQueue(label: "test.ping"))
        var ping = Message(k: "p")
        ping.id = 7; ping.t1 = hostNow(); ping.name = "ipad"; ping.ver = "0.3.0-ios"; ping.dur = 12
        s.send(ping.encoded(), to: UDPSocket.address("127.0.0.1", Ports.clock))
        wait(for: [got], timeout: 3)
        XCTAssertEqual(pong?.id, 7)
        XCTAssertNotNil(pong?.t2); XCTAssertNotNil(pong?.t3)
        XCTAssertEqual(m.peers.first?.name, "ipad")
        XCTAssertEqual(m.peers.first?.os, "ios", "a -ios version is listed as iOS")
    }

    func testStepsDownForANewerMaster() throws {
        let m = try makeMaster(FakeClock())
        defer { m.stop() }
        let down = expectation(description: "demoted")
        m.onDemote = { down.fulfill() }
        let s = try UDPSocket(port: 0)
        defer { s.close() }
        var b = Message(k: "b", s: m.schedule)
        b.mid = "other"; b.since = m.since + 10
        s.send(b.encoded(), to: UDPSocket.address("127.0.0.1", Ports.beacon))
        wait(for: [down], timeout: 3)
    }

    /// N-10: iPhones and iPads find the master by Bonjour and get its beacon by unicast (no broadcast on iOS).
    func testSendsTheBeaconStraightToIOSDevices() {
        XCTAssertTrue(Master.wantsUnicast(os: "ios", ver: "0.3.0-ios"))
        XCTAssertTrue(Master.wantsUnicast(os: nil, ver: "0.2.2-ios"), "an older iOS app says so only in its version")
        XCTAssertFalse(Master.wantsUnicast(os: "mac", ver: "0.4.0"))
        XCTAssertFalse(Master.wantsUnicast(os: "win", ver: "0.3.0"))
        XCTAssertFalse(Master.wantsUnicast(os: nil, ver: nil))
    }
}
