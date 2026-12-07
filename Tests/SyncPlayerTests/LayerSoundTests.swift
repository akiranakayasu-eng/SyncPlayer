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

final class SoundsFollowLayersTests: XCTestCase {
    func testAddingAndRemovingLayersAddsAndRemovesSounds() {
        UserDefaults.standard.set("dark", forKey: "ui.theme")
        let m = AppModel(opts: Options(["SyncPlayer"]))
        var s = Fixtures.richShow()
        let k0 = s.seats.firstIndex { $0.id == s.seatID } ?? 0
        var o = s.seats[k0].outputs[0]
        var l1 = Layer(clipID: "c1"); l1.id = "f1"
        o.layers = [l1]
        s.seats[k0].outputs[0] = o
        s.seats[k0].sounds = []
        m.applyShow(s)
        m.selectedOutput = o.id
        let k = m.show.seats.firstIndex { $0.id == m.show.seatID } ?? 0
        XCTAssertTrue(m.viewSounds.isEmpty)
        // A new Layer with a movie that has no sound yet: the sound is added (off at first)
        let clip2 = m.show.clips.first { $0.id != "c1" }?.id ?? "c2"
        var l2 = Layer(clipID: clip2); l2.id = "f2"
        m.show.seats[k].outputs[0].layers.append(l2)
        XCTAssertEqual(Set(m.viewSounds.map(\.clip)), [clip2], "adding a Layer adds its sound")
        XCTAssertEqual(m.viewSounds.first?.muted, true)
        // Another Layer of the same movie: still one sound
        var l3 = Layer(clipID: clip2); l3.id = "f3"
        m.show.seats[k].outputs[0].layers.append(l3)
        XCTAssertEqual(m.viewSounds.count, 1)
        // Removing one of the two keeps the sound; removing the last one removes it
        m.show.seats[k].outputs[0].layers.removeAll { $0.id == "f3" }
        XCTAssertEqual(m.viewSounds.count, 1)
        m.show.seats[k].outputs[0].layers.removeAll { $0.id == "f2" }
        XCTAssertTrue(m.viewSounds.isEmpty, "removing the last Layer of a movie removes its sound")
        XCTAssertTrue(m.show.seats[k].sounds?.isEmpty ?? false, "and the saved row is gone, not just hidden")
        // The removed Layer's movie leaves the transport too (Akira 2026-12-07: "the sound keeps going after
        // deleting the Layer in Preview"): the follow-up change must still compare with the show before the delete.
        XCTAssertNil(m.transport.nodes[clip2], "the movie of a deleted Layer no longer plays (nor sounds)")
    }
}

final class ScreenLabelTests: XCTestCase {
    func testJoinScreenNames() {
        XCTAssertEqual(AppModel.joinScreenNames(["Screen 1", "Screen 2"]), "Screen 1・2")
        XCTAssertEqual(AppModel.joinScreenNames(["Screen 3"]), "Screen 3")
        XCTAssertEqual(AppModel.joinScreenNames(["Left", "Screen 2"]), "Left・Screen 2")
        XCTAssertEqual(AppModel.joinScreenNames([]), "")
    }
}
