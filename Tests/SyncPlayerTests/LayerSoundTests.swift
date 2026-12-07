import XCTest
@testable import SyncPlayer

/// A Layer's sound switch and the Audio panel are the same state (Akira 2026-12-07).
final class LayerSoundTests: XCTestCase {
    private func model() -> (AppModel, Layer) {
        UserDefaults.standard.set("dark", forKey: "ui.theme")
        let m = AppModel(opts: Options(["SyncPlayer"]))
        var s = Fixtures.richShow()
        var o = s.seats[0].outputs[0]
        var l = Layer(clipID: "c1"); l.id = "ls1"
        o.layers = [l]
        s.seats[0].outputs[0] = o
        s.seats[0].sounds = []
        m.show = s
        m.selectedOutput = o.id
        return (m, l)
    }

    func testLayerSwitchAndSoundsRowAreTheSameState() {
        let (m, l) = model()
        XCTAssertFalse(m.layerSoundOn(l), "no sound row: off")
        m.toggleLayerSound(l.id)
        XCTAssertTrue(m.layerSoundOn(l))
        XCTAssertEqual(m.viewSounds.map(\.clip), ["c1"], "the Audio panel shows the row the Layer made")
        XCTAssertTrue(m.viewAudioOn, "switching a Layer on switches the seat's sound on")
        // Muting in the Audio panel shows on the Layer
        m.updateSound("c1") { $0.muted = true }
        XCTAssertFalse(m.layerSoundOn(l))
        // And switching the Layer on clears the mute (the volume stays)
        m.updateSound("c1") { $0.volume = 0.4 }
        m.toggleLayerSound(l.id)
        XCTAssertTrue(m.layerSoundOn(l))
        XCTAssertEqual(m.viewSounds.first?.volume, 0.4)
        // Off again keeps the row (settings) but mutes it
        m.toggleLayerSound(l.id)
        XCTAssertFalse(m.layerSoundOn(l))
        XCTAssertEqual(m.viewSounds.first?.muted, true)
        XCTAssertEqual(m.viewSounds.first?.volume, 0.4)
    }
}
