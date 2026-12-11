import XCTest
@testable import SyncPlayer

/// #394 ⌥-click on an eye: only that layer, and back.
final class LayerSoloTests: XCTestCase {
    func make() -> OutputConfig {
        var o = OutputConfig(name: "S")
        o.layers = ["a", "b", "c"].map { var l = Layer(clipID: "c"); l.id = $0; return l }
        o.layers[1].visible = false
        return o
    }
    func vis(_ o: OutputConfig) -> [Bool] { o.layers.map(\.visible) }

    func testSoloAndBack() {
        var o = make()
        let before = o.visibilityMap
        o.showOnly("c")
        XCTAssertEqual(vis(o), [false, false, true])
        o.restoreVisibility(before)
        XCTAssertEqual(vis(o), [true, false, true])
    }

    func testSoloOfHiddenLayerShowsIt() {
        var o = make()
        o.showOnly("b")
        XCTAssertEqual(vis(o), [false, true, false])
    }

    func testLayersAddedLaterStay() {
        var o = make()
        let before = o.visibilityMap
        o.showOnly("a")
        var n = Layer(clipID: "c"); n.id = "d"; n.visible = true
        o.layers.append(n)
        o.restoreVisibility(before)
        XCTAssertEqual(vis(o), [true, false, true, true])
    }
}
