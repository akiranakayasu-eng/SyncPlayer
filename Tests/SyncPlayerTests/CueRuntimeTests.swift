import XCTest
@testable import SyncPlayer

/// docs/design/cue-runtime.md: how a due cue command changes the cue layers.
final class CueRuntimeTests: XCTestCase {
    private func due(_ cmd: CueCmd, late: Double = 0) -> CueQueue.Due { CueQueue.Due(seq: 1, cmd: cmd, lateS: late) }

    func testStartCarriesSoundFlag() {
        var r = CueRuntime()
        let a = r.actions(for: due(CueCmd(c: "start", cue: "c1", clip: "a.mov", au: true)))
        XCTAssertEqual(a, [.start(cue: "c1", clip: "a.mov", fromS: 0, outS: nil, speed: 1, opacity: 1, audio: true)])
    }

    func testStartSeeksAheadByLatenessTimesSpeed() {
        var r = CueRuntime()
        let a = r.actions(for: due(CueCmd(c: "start", cue: "c1", clip: "a.mov", inS: 2, sp: 2), late: 0.5))
        XCTAssertEqual(a, [.start(cue: "c1", clip: "a.mov", fromS: 3, outS: nil, speed: 2, opacity: 1, audio: false)])
        XCTAssertEqual(r.running, ["c1"])
    }

    func testStartThatWouldAlreadyBeOverGivesNothing() {
        var r = CueRuntime()
        XCTAssertTrue(r.actions(for: due(CueCmd(c: "start", cue: "c1", clip: "a.mov", out: 1.0), late: 1.5)).isEmpty)
        XCTAssertTrue(r.running.isEmpty)
    }

    func testStopOnlyForARunningCue() {
        var r = CueRuntime()
        XCTAssertTrue(r.actions(for: due(CueCmd(c: "stop", cue: "c1"))).isEmpty)
        _ = r.actions(for: due(CueCmd(c: "start", cue: "c1", clip: "a.mov")))
        XCTAssertEqual(r.actions(for: due(CueCmd(c: "stop", cue: "c1"))), [.stop(cue: "c1")])
        XCTAssertTrue(r.running.isEmpty)
    }

    func testFadeShortensByLatenessAndOpacityIsClamped() {
        var r = CueRuntime()
        XCTAssertEqual(r.actions(for: due(CueCmd(c: "fade", cue: "c1", to: "c2", dur: 2), late: 0.5)), [.fade(from: "c1", to: "c2", durS: 1.5)])
        XCTAssertEqual(r.actions(for: due(CueCmd(c: "opacity", cue: "c1", v: 1.7))), [.setOpacity(cue: "c1", value: 1)])
    }

    func testPanicStopClearsRunning() {
        var r = CueRuntime()
        _ = r.actions(for: due(CueCmd(c: "start", cue: "c1", clip: "a.mov")))
        XCTAssertEqual(r.actions(for: due(CueCmd(c: "panic", pa: "stop"))), [.panic("stop")])
        XCTAssertTrue(r.running.isEmpty)
        _ = r.actions(for: due(CueCmd(c: "start", cue: "c2", clip: "b.mov")))
        _ = r.actions(for: due(CueCmd(c: "panic", pa: "black")))
        XCTAssertEqual(r.running, ["c2"])
    }

    func testUnknownOrIncompleteCommandsGiveNothing() {
        var r = CueRuntime()
        XCTAssertTrue(r.actions(for: due(CueCmd(c: "zoom"))).isEmpty)
        XCTAssertTrue(r.actions(for: due(CueCmd(c: "start", cue: "c1"))).isEmpty)
        XCTAssertEqual(r.actions(for: due(CueCmd(c: "pause"))), [.pauseAll])
    }
}
