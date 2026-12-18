import XCTest
@testable import SyncPlayer

/// docs/design/cue-runtime.md: the cue layers of a node (what plays, where, how bright).
final class CueLayersTests: XCTestCase {
    private func start(_ cue: String, from: Double = 0, out: Double? = nil, opacity: Double = 1) -> CueAction {
        .start(cue: cue, clip: "a.mov", fromS: from, outS: out, speed: 1, opacity: opacity, audio: false)
    }

    func testStartOpensAndPositionAdvances() {
        var l = CueLayers()
        XCTAssertEqual(l.apply(start("c1", from: 2), now: 100), [.open(id: "c1", clip: "a.mov", fromS: 2)])
        XCTAssertEqual(l.position(of: "c1", now: 101.5), 3.5)
        XCTAssertEqual(l.order, ["c1"])
    }

    func testRestartClosesTheOldOne() {
        var l = CueLayers()
        _ = l.apply(start("c1"), now: 0)
        XCTAssertEqual(l.apply(start("c1", from: 5), now: 10),
                       [.close(id: "c1"), .open(id: "c1", clip: "a.mov", fromS: 5)])
        XCTAssertEqual(l.order, ["c1"])
    }

    func testStopClosesAndUnknownStopDoesNothing() {
        var l = CueLayers()
        XCTAssertTrue(l.apply(.stop(cue: "c1"), now: 0).isEmpty)
        _ = l.apply(start("c1"), now: 0)
        XCTAssertEqual(l.apply(.stop(cue: "c1"), now: 1), [.close(id: "c1")])
        XCTAssertTrue(l.order.isEmpty)
    }

    func testPauseHoldsAndResumePlaysFromTheSamePlace() {
        var l = CueLayers()
        _ = l.apply(start("c1", from: 1), now: 10)
        XCTAssertEqual(l.apply(.pauseAll, now: 12), [.hold(id: "c1", atS: 3)])
        XCTAssertEqual(l.position(of: "c1", now: 20), 3)   // still held
        XCTAssertEqual(l.apply(.resumeAll, now: 20), [.play(id: "c1", fromS: 3)])
        XCTAssertEqual(l.position(of: "c1", now: 21), 4)
    }

    func testFadeOutAndIn() {
        var l = CueLayers()
        _ = l.apply(start("c1"), now: 0)
        _ = l.apply(start("c2"), now: 0)
        _ = l.apply(.fade(from: "c1", to: "c2", durS: 2), now: 10)
        XCTAssertEqual(l.opacity(of: "c1", now: 11, live: nil), 0.5, accuracy: 1e-9)
        XCTAssertEqual(l.opacity(of: "c2", now: 11, live: nil), 0.5, accuracy: 1e-9)
        XCTAssertEqual(l.finished(now: 11.9, durationOf: { _ in nil }), [])
        XCTAssertEqual(l.finished(now: 12, durationOf: { _ in nil }), ["c1"])
    }

    func testLiveValueReplacesBaseAndBlackoutHides() {
        var l = CueLayers()
        _ = l.apply(start("c1", opacity: 0.8), now: 0)
        XCTAssertEqual(l.opacity(of: "c1", now: 1, live: nil), 0.8, accuracy: 1e-9)
        XCTAssertEqual(l.opacity(of: "c1", now: 1, live: 0.3), 0.3, accuracy: 1e-9)
        _ = l.apply(.setOpacity(cue: "c1", value: 0.6), now: 1)
        XCTAssertEqual(l.opacity(of: "c1", now: 1, live: nil), 0.6, accuracy: 1e-9)
        _ = l.apply(.panic("black"), now: 2)
        XCTAssertEqual(l.opacity(of: "c1", now: 2, live: 1), 0)
        _ = l.apply(start("c2"), now: 3)   // the next start lifts the blackout
        XCTAssertEqual(l.opacity(of: "c2", now: 3, live: nil), 1)
    }

    func testFinishedByOutOrByTheClipsOwnEnd() {
        var l = CueLayers()
        _ = l.apply(start("c1", out: 4), now: 0)
        _ = l.apply(start("c2"), now: 0)
        XCTAssertEqual(l.finished(now: 3.9, durationOf: { _ in 10 }), [])
        XCTAssertEqual(l.finished(now: 4, durationOf: { _ in 10 }), ["c1"])
        XCTAssertEqual(Set(l.finished(now: 10, durationOf: { _ in 10 })), ["c1", "c2"])
        _ = l.apply(.pauseAll, now: 5)
        XCTAssertEqual(l.finished(now: 50, durationOf: { _ in 10 }), [])   // a paused cue does not end
    }

    func testPanicStopClosesEverything() {
        var l = CueLayers()
        _ = l.apply(start("c1"), now: 0)
        _ = l.apply(start("c2"), now: 0)
        XCTAssertEqual(l.apply(.panic("stop"), now: 1), [.close(id: "c1"), .close(id: "c2")])
        XCTAssertTrue(l.order.isEmpty)
    }
}
