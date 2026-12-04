import XCTest
@testable import SyncPlayer

/// N-: the network protocol, the clock and the timeline (docs/check-items.md section N).
final class SyncTests: XCTestCase {
    // N-1 Messages round-trip, and unknown fields from a newer version are ignored.
    func testMessageRoundTripAndForwardCompat() throws {
        var m = Message(k: "b")
        m.s = Schedule(epoch: 3, playing: true, anchorHost: 100.5, anchorMedia: 2, cycle: 20)
        m.mid = "x"; m.since = 5; m.ver = "0.4.0 (abc)"; m.sa = ["Mac-1": "B"]; m.dv = 47802
        m.sh = ShowRef(id: "s", rev: "0123456789abcdef", size: 10, port: 47802)
        let back = try XCTUnwrap(Message.decode(m.encoded()))
        XCTAssertEqual(back.s, m.s); XCTAssertEqual(back.sa, m.sa); XCTAssertEqual(back.sh, m.sh); XCTAssertEqual(back.dv, 47802)
        let future = #"{"k":"b","zzz":{"a":1},"s":{"epoch":1,"playing":false,"anchorHost":0,"anchorMedia":0,"newThing":7}}"#
        XCTAssertNotNil(Message.decode(Data(future.utf8)))
        XCTAssertNil(Message.decode(Data("garbage".utf8)))
        XCTAssertNil(Message.decode(Data(#"{"s":{}}"#.utf8)), "no kind = not a message")
    }

    // N-1 Absent optional fields are omitted, not null (docs/protocol.md: other OSes read the same bytes).
    func testNoNulls() throws {
        let text = String(decoding: Message(k: "p").encoded(), as: UTF8.self)
        XCTAssertFalse(text.contains("null"), text)
        let d = String(decoding: try JSONEncoder().encode(DeviceInfo(name: "n", ver: "v")), as: UTF8.self)
        XCTAssertFalse(d.contains("null"), d)
    }

    // N-2 Schedule from an old master (no cycle) reads.
    func testScheduleWithoutCycle() throws {
        let s = try JSONDecoder().decode(Schedule.self, from: Data(#"{"epoch":1,"playing":true,"anchorHost":1,"anchorMedia":0}"#.utf8))
        XCTAssertNil(s.cycle)
    }

    // N-3 The clock estimate finds the offset and ignores bad round trips.
    func testClockSyncEstimatesOffset() {
        let c = ClockSync()
        XCTAssertFalse(c.ready)
        let offset = 12.345   // master clock - local clock
        for i in 0..<20 {
            let t1 = Double(i)
            let one = 0.002 + 0.0001 * Double(i % 3)   // one-way delay
            c.add(t1: t1, t2: t1 + one + offset, t3: t1 + one + offset + 0.0005, t4: t1 + 2 * one + 0.0005)
        }
        XCTAssertTrue(c.ready)
        XCTAssertEqual(c.offset, offset, accuracy: 0.0005)
        let good = c.offset
        c.add(t1: 100, t2: 100.3 + offset + 50, t3: 100.3 + offset + 50, t4: 100.6)   // rtt 0.6 s: dropped
        c.add(t1: 100, t2: 100, t3: 105, t4: 101)                                       // negative rtt: dropped
        XCTAssertEqual(c.offset, good)
        let n = c.count
        for i in 0..<200 { c.add(t1: Double(i), t2: Double(i) + offset, t3: Double(i) + offset, t4: Double(i)) }
        XCTAssertLessThanOrEqual(c.count, 120)
        XCTAssertGreaterThan(c.count, n)
        c.reset()
        XCTAssertEqual(c.count, 0); XCTAssertEqual(c.offset, 0)
    }

    // N-4 The timeline: stopped = the anchor; playing = anchor + time since; never before the anchor.
    func testTimeline() {
        let t = Transport()
        XCTAssertNil(t.timeline(atLocal: 10), "no schedule yet")
        t.schedule = Schedule(epoch: 1, playing: false, anchorHost: 50, anchorMedia: 7)
        t.clockOffset = { 0 }
        XCTAssertEqual(t.timeline(atLocal: 1000), 7)
        t.schedule = Schedule(epoch: 2, playing: true, anchorHost: 50, anchorMedia: 7)
        XCTAssertEqual(t.timeline(atLocal: 53), 10)
        XCTAssertEqual(t.timeline(atLocal: 40), 7, "a start in the future waits at the anchor")
        t.clockOffset = { 100 }   // master clock is 100 s ahead of this Mac
        XCTAssertEqual(t.timeline(atLocal: -47), 10)
        t.clockOffset = { nil }
        XCTAssertNil(t.timeline(atLocal: 0), "clock not known yet")
    }

    // N-5 Loop length: the common cycle wins over the longest clip.
    func testTransportDuration() {
        let t = Transport()
        XCTAssertEqual(t.duration, 0)
        t.schedule = Schedule(epoch: 1, playing: true, anchorHost: 0, anchorMedia: 0, cycle: 12)
        XCTAssertEqual(t.duration, 12)
    }

    // N-6 Version comparing leaves out Windows / iOS / Linux versions.
    func testComparesVersion() {
        XCTAssertTrue(AppModel.comparesVersion(ver: "0.4.0 (abc)", os: "mac"))
        XCTAssertFalse(AppModel.comparesVersion(ver: "0.2.0-win", os: nil))
        XCTAssertFalse(AppModel.comparesVersion(ver: "0.2.2-ios", os: nil))
        XCTAssertFalse(AppModel.comparesVersion(ver: "0.4.0", os: "win"))
        XCTAssertTrue(AppModel.comparesVersion(ver: "0.3.9 (abc)", os: nil))
    }

    // N-7 Column header: ascending, descending, then back to the list's own order.
    func testNextSort() {
        var s: AppModel.ListSort? = nil
        s = AppModel.nextSort(s, .fileName); XCTAssertEqual(s, .init(key: .fileName, ascending: true))
        s = AppModel.nextSort(s, .fileName); XCTAssertEqual(s, .init(key: .fileName, ascending: false))
        s = AppModel.nextSort(s, .fileName); XCTAssertNil(s)
        s = AppModel.nextSort(.init(key: .length, ascending: false), .layerName)
        XCTAssertEqual(s, .init(key: .layerName, ascending: true), "another column starts ascending")
    }

    // N-8 Fixed ports (docs/protocol.md and the Windows / iOS players use the same numbers).
    func testPorts() {
        XCTAssertEqual(Ports.beacon, 47800); XCTAssertEqual(Ports.clock, 47801)
    }
}
