import XCTest
@testable import SyncPlayer

/// L-: the order of layers and folders (docs/check-items.md section L). The front layer is the LAST in `layers`.
final class LayerOrderTests: XCTestCase {
    func make(_ spec: [(String, String?)]) -> OutputConfig {
        var o = OutputConfig(name: "S")
        o.layerFolders = [Folder(id: "f", name: "F"), Folder(id: "g", name: "G")]
        o.layers = spec.map { var l = Layer(clipID: "c"); l.id = $0.0; l.folder = $0.1; return l }
        return o
    }
    func ids(_ o: OutputConfig) -> [String] { o.layers.map(\.id) }

    /// The layers of each folder sit next to each other.
    func together(_ o: OutputConfig) -> Bool {
        var seen = Set<String>(), prev: String? = nil
        for l in o.layers {
            if let f = l.folder, f != prev, seen.contains(f) { return false }
            if let f = l.folder { seen.insert(f) }
            prev = l.folder
        }
        return true
    }

    // L-1 Plain steps without folders.
    func testStepWithoutFolders() {
        var o = make([("a", nil), ("b", nil), ("c", nil)])
        o.stepLayer(at: 0, by: 1)
        XCTAssertEqual(ids(o), ["b", "a", "c"])
        o.stepLayer(at: 1, by: -1)
        XCTAssertEqual(ids(o), ["a", "b", "c"])
        XCTAssertEqual(o.stepLayer(at: 2, by: 1), .moved, "the front layer has nowhere to go")
        XCTAssertEqual(ids(o), ["a", "b", "c"])
        XCTAssertEqual(o.stepLayer(at: 9, by: 1), .moved, "out of range: nothing happens")
    }

    // L-2 A layer at the edge of its folder does not step out (#98).
    func testStepStopsAtFolderEdge() {
        var o = make([("a", nil), ("b", "f"), ("c", "f"), ("d", nil)])
        XCTAssertEqual(o.stepLayer(at: 2, by: 1), .atFolderEdge)
        XCTAssertEqual(o.stepLayer(at: 1, by: -1), .atFolderEdge)
        XCTAssertEqual(ids(o), ["a", "b", "c", "d"])
        XCTAssertEqual(o.stepLayer(at: 1, by: 1), .moved, "inside the folder it moves")
        XCTAssertEqual(ids(o), ["a", "c", "b", "d"])
        XCTAssertTrue(together(o))
    }

    // L-3 A layer next to another folder's block jumps over the whole block (#98).
    func testStepJumpsOverAFolderBlock() {
        var o = make([("a", nil), ("b", "f"), ("c", "f"), ("d", "f"), ("e", nil)])
        o.stepLayer(at: 0, by: 1)
        XCTAssertEqual(ids(o), ["b", "c", "d", "a", "e"])
        o.stepLayer(at: 4, by: -1)
        XCTAssertTrue(together(o))
        var p = make([("x", nil), ("b", "f"), ("c", "f"), ("e", nil)])
        p.stepLayer(at: 3, by: -1)
        XCTAssertEqual(ids(p), ["x", "e", "b", "c"], "e (in front) steps back over the f block")
    }

    // L-4 Dropping a layer on a row: above / below, joining that row's folder.
    func testDropLayer() {
        var o = make([("a", nil), ("b", "f"), ("c", "f"), ("d", nil)])   // shown front first: d c b a
        o.dropLayer("a", onto: "c", below: false)                        // above c in the list = after c in the array
        XCTAssertEqual(o.layers.first { $0.id == "a" }?.folder, "f", "dropped among a folder's layers it joins")
        XCTAssertTrue(together(o))
        o.dropLayer("a", onto: "d", below: true)
        XCTAssertNil(o.layers.first { $0.id == "a" }?.folder, "dropped on a loose layer it leaves the folder")
        XCTAssertEqual(Set(ids(o)), ["a", "b", "c", "d"])
        var q = make([("a", nil), ("b", nil)])
        q.dropLayer("a", onto: "zz", below: true)
        XCTAssertEqual(ids(q), ["a", "b"], "an unknown target changes nothing")
    }

    // L-5 Dropping a folder moves its block as one and never into another folder.
    func testDropFolder() {
        var o = make([("a", nil), ("b", "f"), ("c", "f"), ("d", "g"), ("e", "g"), ("h", nil)])
        o.dropFolder("f", onto: "d", below: false)
        XCTAssertTrue(together(o))
        XCTAssertEqual(Set(ids(o)), ["a", "b", "c", "d", "e", "h"])
        let f = o.layers.filter { $0.folder == "f" }.map(\.id)
        XCTAssertEqual(f.count, 2)
        var p = make([("a", nil), ("b", "f"), ("c", "f")])
        p.dropFolder("f", onto: "b", below: true)
        XCTAssertEqual(ids(p), ["a", "b", "c"], "dropped on its own row: nothing")
    }

    // L-6 A folder that does not exist is not joined.
    func testSetFolderNeedsTheFolder() {
        var o = make([("a", nil), ("b", nil)])
        o.setFolder(["a"], to: "nope")
        XCTAssertNil(o.layers[0].folder)
        o.setFolder(["a"], to: "f")
        XCTAssertEqual(o.layers[0].folder, "f")
    }

    // L-7 Whatever is pressed or dragged, no layer is lost or doubled and folders stay together.
    func testRandomMovesKeepTheStack() {
        var rng = SeededGenerator(seed: 42)
        for _ in 0..<200 {
            var spec: [(String, String?)] = []
            for i in 0..<Int.random(in: 2...9, using: &rng) { spec.append(("l\(i)", [nil, "f", "g"].randomElement(using: &rng)!)) }
            var o = make(spec)
            o.regroupLayers()
            let all = Set(ids(o))
            for _ in 0..<12 {
                switch Int.random(in: 0...3, using: &rng) {
                case 0: o.stepLayer(at: Int.random(in: 0..<o.layers.count, using: &rng), by: [1, -1].randomElement(using: &rng)!)
                case 1: o.dropLayer(ids(o).randomElement(using: &rng)!, onto: ids(o).randomElement(using: &rng)!, below: Bool.random(using: &rng))
                case 2: o.dropFolder(["f", "g"].randomElement(using: &rng)!, onto: ids(o).randomElement(using: &rng)!, below: Bool.random(using: &rng))
                default: o.setFolder([ids(o).randomElement(using: &rng)!], to: [nil, "f", "g"].randomElement(using: &rng)!)
                }
                XCTAssertEqual(ids(o).count, all.count)
                XCTAssertEqual(Set(ids(o)), all)
                XCTAssertTrue(together(o), "folders apart after a move: \(o.layers.map { "\($0.id):\($0.folder ?? "-")" })")
            }
        }
    }

    // #385 ⌘] / ⌘[ on several layers: they keep their order, one at the edge stays.
    func testStepLayersKeepsOrder() {
        var o = make([("a", nil), ("b", nil), ("c", nil), ("d", nil)])
        o.stepLayers(["a", "b"], by: 1)
        XCTAssertEqual(ids(o), ["c", "a", "b", "d"])
        o.stepLayers(["b", "d"], by: 1)       // d is already at the front: stays; b steps over d? no: d is not moved, b is blocked by d being picked
        XCTAssertEqual(ids(o), ["c", "a", "b", "d"])
        o.stepLayers(["c"], by: -1)           // already at the back
        XCTAssertEqual(ids(o), ["c", "a", "b", "d"])
        o.stepLayers(["b"], by: -1)
        XCTAssertEqual(ids(o), ["c", "b", "a", "d"])
    }

    // #385 ⇧⌘] / ⇧⌘[ : to the very front / back, out of folders, the picked layers keeping their order.
    func testSendLayersToEdges() {
        var o = make([("a", "f"), ("b", "f"), ("c", nil), ("d", nil)])
        o.sendLayers(["a", "c"], toFront: true)
        XCTAssertEqual(ids(o).suffix(2), ["a", "c"])
        XCTAssertNil(o.layers.first { $0.id == "a" }?.folder)
        XCTAssertTrue(together(o))
        o.sendLayers(["d"], toFront: false)
        XCTAssertEqual(ids(o).first, "d")
        XCTAssertEqual(Set(ids(o)), ["a", "b", "c", "d"])
    }
}

/// A repeatable random sequence, so a failure can be run again.
struct SeededGenerator: RandomNumberGenerator {
    var state: UInt64
    init(seed: UInt64) { state = seed }
    mutating func next() -> UInt64 {
        state &+= 0x9E3779B97F4A7C15
        var z = state
        z = (z ^ (z >> 30)) &* 0xBF58476D1CE4E5B9
        z = (z ^ (z >> 27)) &* 0x94D049BB133111EB
        return z ^ (z >> 31)
    }
}
