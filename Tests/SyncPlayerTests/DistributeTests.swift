import XCTest
@testable import SyncPlayer

/// 「Screen に対して均等配置」(Akira 2026-12-07): each picked layer fits its cell at its own aspect.
final class DistributeTests: XCTestCase {
    private func size(_ c: [Double]) -> (w: Double, h: Double) { (c[2] - c[0], c[5] - c[1]) }

    func testFitRectKeepsAspectAndCentres() {
        // A 16:9 picture in a tall cell of a 16:9 Screen (one third of the width, the full height).
        let c = AppModel.fitRect(cell: (0, 0, 1.0 / 3, 1), videoAspect: 16.0 / 9, viewAspect: 16.0 / 9)
        let s = size(c)
        XCTAssertEqual(s.w, 1.0 / 3, accuracy: 1e-9)                 // as wide as the cell
        // Pixel aspect = (w * view) / h must equal the video's aspect.
        XCTAssertEqual(s.w * (16.0 / 9) / s.h, 16.0 / 9, accuracy: 1e-9)
        XCTAssertEqual((c[1] + c[5]) / 2, 0.5, accuracy: 1e-9)       // centred vertically
    }

    func testFitRectWideCellAndPortraitVideo() {
        // A portrait 9:16 video in a wide cell: as tall as the cell, centred sideways.
        let c = AppModel.fitRect(cell: (0.5, 0, 0.5, 1), videoAspect: 9.0 / 16, viewAspect: 16.0 / 9)
        let s = size(c)
        XCTAssertEqual(s.h, 1, accuracy: 1e-9)
        XCTAssertEqual(s.w * (16.0 / 9) / s.h, 9.0 / 16, accuracy: 1e-9)
        XCTAssertEqual((c[0] + c[2]) / 2, 0.75, accuracy: 1e-9)
    }
}

final class DistributeModelTests: XCTestCase {
    private func model(_ n: Int) -> AppModel {
        UserDefaults.standard.set("dark", forKey: "ui.theme")
        let m = AppModel(opts: Options(["SyncPlayer"]))
        var s = Fixtures.richShow()
        var o = s.seats[0].outputs[0]
        o.layers = (1...n).map { k in var l = Layer(clipID: "c1"); l.id = "d\(k)"; return l }
        s.seats[0].outputs[0] = o
        m.show = s
        m.selectedOutput = o.id
        return m
    }

    func testHorizontalDistributeMakesEqualCellsLeftToRight() {
        let m = model(3)
        let ids = m.layersInListOrder.map(\.id)
        m.selectedLayer = ids[0]
        m.selectAllRows(layers: true)
        m.distributeOnScreen(.horizontal)
        let va = m.selectedOutputAspect
        let oi = m.editOutputIndex!
        let boxes = m.editOutputs[oi].layers.compactMap { m.layerBox($0, viewAspect: va) }.sorted { $0.minX < $1.minX }
        XCTAssertEqual(boxes.count, 3)
        for (k, b) in boxes.enumerated() {
            XCTAssertEqual(Double(b.midX), (Double(k) + 0.5) / 3, accuracy: 1e-6, "cell \(k) is centred")
            XCTAssertLessThanOrEqual(Double(b.width), 1.0 / 3 + 1e-9)
        }
        XCTAssertTrue(m.editOutputs[oi].layers.allSatisfy { $0.look.posX == 0 && $0.look.scale == 1 })
    }

    func testGridDistributeCentresAShortLastRow() {
        let m = model(3)
        m.selectedLayer = m.layersInListOrder[0].id
        m.selectAllRows(layers: true)
        m.distributeOnScreen(.grid(cols: 2))
        let va = m.selectedOutputAspect
        let oi = m.editOutputIndex!
        let boxes = m.editOutputs[oi].layers.compactMap { m.layerBox($0, viewAspect: va) }
        let bottom = boxes.filter { $0.midY < 0.5 }
        XCTAssertEqual(bottom.count, 1)
        XCTAssertEqual(Double(bottom[0].midX), 0.5, accuracy: 1e-6)   // the single last-row layer sits in the middle
    }
}

/// #390 ⌥-drag duplicates: the copy is what moves (the same copy as ⌘D).
final class OptionDragDuplicateTests: XCTestCase {
    func testDuplicateLeavesTheOriginalAndSelectsTheCopy() {
        UserDefaults.standard.set("dark", forKey: "ui.theme")
        let m = AppModel(opts: Options(["SyncPlayer"]))
        var s = Fixtures.richShow()
        var o = s.seats[0].outputs[0]
        o.layers = (1...2).map { k in var l = Layer(clipID: "c1"); l.id = "d\(k)"; l.look.posX = 0.1 * Double(k); return l }
        s.seats[0].outputs[0] = o
        m.show = s
        m.selectedOutput = o.id
        m.selectedLayer = "d1"
        m.duplicateLayer()
        let oi = m.editOutputIndex!
        let layers = m.editOutputs[oi].layers
        XCTAssertEqual(layers.count, 3)
        XCTAssertEqual(layers.first { $0.id == "d1" }?.look.posX ?? -1, 0.1, accuracy: 1e-12, "the original stays")
        XCTAssertNotEqual(m.selectedLayer, "d1")
        let copy = layers.first { $0.id == m.selectedLayer }
        XCTAssertEqual(copy?.look.posX ?? -1, 0.1, accuracy: 1e-12, "the copy starts where the original is")
    }
}
