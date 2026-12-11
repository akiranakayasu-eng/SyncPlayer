import XCTest
@testable import SyncPlayer

/// #389 Lock: not picked in the Preview, not deleted, and old files read as unlocked.
final class LayerLockTests: XCTestCase {
    private func model() -> AppModel {
        UserDefaults.standard.set("dark", forKey: "ui.theme")
        let m = AppModel(opts: Options(["SyncPlayer"]))
        var s = Fixtures.richShow()
        var o = s.seats[0].outputs[0]
        o.layers = (1...2).map { k in var l = Layer(clipID: "c1"); l.id = "k\(k)"; return l }   // both cover the whole Screen; k2 is in front
        s.seats[0].outputs[0] = o
        m.show = s
        m.selectedOutput = o.id
        return m
    }

    func testOldJSONReadsUnlocked() throws {
        let json = #"{"id":"a","clipID":"c1"}"#.data(using: .utf8)!
        let l = try JSONDecoder().decode(Layer.self, from: json)
        XCTAssertFalse(l.isLocked)
        XCTAssertNil(l.locked)
    }

    func testLockedIsWrittenOnlyWhenLocked() throws {
        var l = Layer(clipID: "c1")
        XCTAssertFalse(String(decoding: try JSONEncoder().encode(l), as: UTF8.self).contains("locked"))
        l.locked = true
        let back = try JSONDecoder().decode(Layer.self, from: JSONEncoder().encode(l))
        XCTAssertTrue(back.isLocked)
    }

    func testPickSkipsALockedLayer() {
        let m = model()
        XCTAssertEqual(m.topLayer(at: SIMD2(0.5, 0.5))?.id, "k2")
        m.setLayersLocked(["k2"], true)
        XCTAssertEqual(m.topLayer(at: SIMD2(0.5, 0.5))?.id, "k1", "the layer under the locked one is picked")
        m.setLayersLocked(["k1"], true)
        XCTAssertNil(m.topLayer(at: SIMD2(0.5, 0.5)))
        m.unlockAllLayers()
        XCTAssertEqual(m.topLayer(at: SIMD2(0.5, 0.5))?.id, "k2")
    }

    func testLockedLayerIsNotDeleted() {
        let m = model()
        m.setLayersLocked(["k2"], true)
        m.selectedLayer = "k2"
        m.removeLayer()   // nothing is asked: only a locked layer is picked
        XCTAssertEqual(m.editOutputs[m.editOutputIndex!].layers.count, 2)
    }

    func testToggleLockOfPicked() {
        let m = model()
        m.selectedLayer = "k1"
        m.toggleLockOfPicked()
        XCTAssertEqual(m.editOutputs[m.editOutputIndex!].layers.filter(\.isLocked).map(\.id), ["k1"])
        m.toggleLockOfPicked()
        XCTAssertTrue(m.editOutputs[m.editOutputIndex!].layers.allSatisfy { !$0.isLocked })
    }
}
