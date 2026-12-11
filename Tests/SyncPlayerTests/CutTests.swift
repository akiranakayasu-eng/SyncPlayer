import XCTest
@testable import SyncPlayer

/// C-: Cut and mesh (docs/check-items.md section C).
final class CutTests: XCTestCase {
    // C-1 A Cut's rectangle stays inside the frame and is not smaller than 1 %.
    func testClamp() throws {
        let c = try JSONDecoder().decode(Cut.self, from: Data(#"{"id":"k","x":0.9,"y":-1,"w":5,"h":0}"#.utf8))
        XCTAssertEqual(c.w, 1); XCTAssertEqual(c.h, 0.01)
        XCTAssertGreaterThanOrEqual(c.x, 0); XCTAssertLessThanOrEqual(c.x + c.w, 1 + 1e-12)
        XCTAssertGreaterThanOrEqual(c.y, 0); XCTAssertLessThanOrEqual(c.y + c.h, 1 + 1e-12)
    }

    // C-2 An outline of fewer than 3 points is no outline.
    func testShortOutlineIsDropped() throws {
        let c = try JSONDecoder().decode(Cut.self, from: Data(#"{"id":"k","shape":[{"x":0,"y":0},{"x":1,"y":1}]}"#.utf8))
        XCTAssertTrue(c.shape.isEmpty)
    }

    // C-3 Adding a point keeps the outline's look (the curve is split, not changed).
    func testInsertPointKeepsTheCurve() {
        var c = Fixtures.rect()
        var p0 = CutPoint(0.1, 0.1); p0.ox = 0.1; p0.oy = 0.9
        var p1 = CutPoint(0.9, 0.1); p1.ix = 0.9; p1.iy = 0.9
        c.shape = [p0, p1, CutPoint(0.5, 0.95)]
        let before = (0...10).map { c.segmentPoint(0, Double($0) / 10)! }
        var d = c
        let idx = d.insertPoint(onSegment: 0, at: 0.4)
        XCTAssertEqual(idx, 1)
        XCTAssertEqual(d.shape.count, 4)
        // every old point of the curve is still on the new two pieces
        var after: [(x: Double, y: Double)] = []
        for seg in 0...1 {
            for i in 0...10 { after.append(d.segmentPoint(seg, Double(i) / 10.0)!) }
        }
        func dist(_ a: (x: Double, y: Double), _ pts: [(x: Double, y: Double)]) -> Double {
            var best = 1.0
            for q in pts { best = min(best, hypot(q.x - a.x, q.y - a.y)) }
            return best
        }
        for p in before { XCTAssertLessThan(dist(p, after), 0.06, "old curve point \(p) is near the new curve") }
        XCTAssertNil(Cut(id: "e", name: "e").segmentPoint(0, 0.5), "no outline, no point")
    }

    // C-3 Insert at the ends of the range does not create a double point.
    func testInsertPointClampsT() {
        var c = Fixtures.rect(); c.shape = Fixtures.roundShape(6)
        let n = c.shape.count
        _ = c.insertPoint(onSegment: 5, at: 5)   // t is limited; the segment wraps to point 0
        XCTAssertEqual(c.shape.count, n + 1)
    }

    // C-4 Fit the rectangle to the outline: the outline keeps its place in the movie.
    func testFitRectToShapeKeepsPlace() {
        var c = Cut(id: "k", name: "k", x: 0, y: 0, w: 1, h: 1)
        c.shape = [CutPoint(0.2, 0.3), CutPoint(0.6, 0.3), CutPoint(0.6, 0.8), CutPoint(0.2, 0.8)]
        let moviePoints = c.shape.map { (c.x + $0.x * c.w, c.y + $0.y * c.h) }
        c.fitRectToShape()
        XCTAssertEqual(c.x, 0.2, accuracy: 1e-9); XCTAssertEqual(c.w, 0.4, accuracy: 1e-9)
        XCTAssertEqual(c.y, 0.3, accuracy: 1e-9); XCTAssertEqual(c.h, 0.5, accuracy: 1e-9)
        let now = c.shape.map { (c.x + $0.x * c.w, c.y + $0.y * c.h) }
        for (a, b) in zip(moviePoints, now) { XCTAssertEqual(a.0, b.0, accuracy: 1e-9); XCTAssertEqual(a.1, b.1, accuracy: 1e-9) }
        // an inverted outline is not shrunk (its picture is the outside)
        var inv = Cut(id: "i", name: "i"); inv.shape = c.shape; inv.invert = true
        inv.fitRectToShape()
        XCTAssertEqual(inv.w, 1)
    }

    // C-5 shapeKey changes when the outline changes and is empty without one.
    func testShapeKey() {
        var c = Fixtures.rect()
        XCTAssertEqual(c.shapeKey, "")
        c.shape = Fixtures.roundShape(5)
        let k1 = c.shapeKey
        c.shape[0].x += 0.01
        XCTAssertNotEqual(k1, c.shapeKey)
        c.invert = true
        XCTAssertNotEqual(k1, c.shapeKey)
    }

    // C-6 A Cut belongs to its layer (Akira 2026-12-05): it is written on the layer, not on the movie.
    func testLayerOwnsItsCutInTheFile() throws {
        let s = Fixtures.richShow()
        XCTAssertNotNil(s.seats[0].outputs[0].layers[1].cut)
        XCTAssertTrue(s.clips.allSatisfy { $0.cuts.isEmpty })
        let data = try JSONEncoder().encode(s)
        let text = String(decoding: data, as: UTF8.self)
        XCTAssertFalse(text.contains("\"cutID\""), "no id pointing at a movie's Cut any more")
        XCTAssertFalse(text.contains("\"cuts\""), "movies do not hold Cuts any more")
        let back = try JSONDecoder().decode(Show.self, from: data)
        XCTAssertEqual(back.seats[0].outputs[0].layers[1].cut, s.seats[0].outputs[0].layers[1].cut)
    }

    // C-7 An older show (a movie's Cuts + layers pointing at them) opens with every Cut on its layer.
    func testMigrateCutsToLayers() throws {
        var k1 = Fixtures.rect("k1"); k1.shape = Fixtures.roundShape(); k1.name = "one"
        var k2 = Fixtures.rect("k2"); k2.name = "two"
        let cuts = String(decoding: try JSONEncoder().encode([k1, k2]), as: UTF8.self)
        let json = #"""
        {"clips":[{"id":"c1","path":"/a.mov","cuts":\#(cuts)},{"id":"c2","path":"/b.mov"}],
         "seats":[{"name":"A","outputs":[{"name":"S","layers":[
           {"id":"a","clipID":"c1","cutID":"k1"},{"id":"b","clipID":"c1","cutID":"k2"},{"id":"c","clipID":"c1"},
           {"id":"d","clipID":"c1","cutID":"gone"},{"id":"e","clipID":"c1","cutID":"k1"},{"id":"f","clipID":"c2","cutID":"k1"}]}]}]}
        """#
        let s = try Fixtures.decode(json)
        let ls = s.seats[0].outputs[0].layers
        XCTAssertEqual(ls[0].cut?.name, "one")
        XCTAssertEqual(ls[0].cut?.shape, k1.shape)
        XCTAssertEqual(ls[1].cut?.name, "two")
        XCTAssertNil(ls[2].cut, "the whole movie stays the whole movie")
        XCTAssertNil(ls[3].cut, "a Cut that is gone is cleared")
        XCTAssertEqual(ls[4].cut?.shape, k1.shape, "another layer of the same Cut gets its own copy")
        XCTAssertNotEqual(ls[0].cut?.id, ls[4].cut?.id)
        XCTAssertNil(ls[5].cut, "a Cut of another movie is not borrowed")
        XCTAssertTrue(s.clips.allSatisfy { $0.cuts.isEmpty })
        XCTAssertEqual(s.clips.count, 2, "no movie entry is added")
        XCTAssertEqual(Fixtures.problems(s), [])
        XCTAssertTrue(ls.allSatisfy { $0.legacyCutID == nil })
    }

    // C-7b Every Cut has its own id, so the editor finds the layer by it; a new id is never one in use.
    func testCutIDsAreUnique() {
        var s = Fixtures.richShow()
        let used = s.newCutID()
        XCTAssertNotEqual(used, "k1")
        var l = s.seats[0].outputs[0].layers[1]
        l.id = "copy"; l.cut?.id = s.newCutID()
        s.seats[0].outputs[0].layers.append(l)
        XCTAssertEqual(Fixtures.problems(s), [])
        XCTAssertEqual(s.layerPosition(cutID: l.cut!.id)?.l, 2)
        XCTAssertEqual(s.layerPosition(cutID: "k1")?.l, 1)
        XCTAssertNil(s.layerPosition(cutID: "nope"))
    }

    // S-4b A hand-edited show can repeat an inline Slice id across Seats.
    func testDuplicateInlineSliceIDsAreFixedOnRead() throws {
        let s = try Fixtures.decode(#"""
        {"clips":[{"id":"c","path":"/a.mov"}],"seats":[
          {"id":"a","outputs":[{"layers":[{"id":"first","clipID":"c","cut":{"id":"same","x":0.1,"w":0.5}}]}]},
          {"id":"b","outputs":[{"layers":[
            {"id":"second","clipID":"c","cut":{"id":"same","x":0.2,"w":0.5}},
            {"id":"third","clipID":"c","cut":{"id":"k1","x":0.3,"w":0.5}}
          ]}]}
        ]}
        """#)
        let first = try XCTUnwrap(s.seats[0].outputs[0].layers[0].cut)
        let second = try XCTUnwrap(s.seats[1].outputs[0].layers[0].cut)
        let third = try XCTUnwrap(s.seats[1].outputs[0].layers[1].cut)
        XCTAssertEqual(first.id, "same")
        XCTAssertEqual(third.id, "k1")
        XCTAssertEqual(Set([first.id, second.id, third.id]).count, 3)
        XCTAssertEqual(second.x, 0.2)
        XCTAssertEqual(s.layerPosition(cutID: second.id)?.k, 1)
        XCTAssertEqual(try JSONDecoder().decode(Show.self, from: JSONEncoder().encode(s)).seats, s.seats)
    }

    // C-9 Replacing a layer's movie keeps the layer's Cut (Akira 2026-12-05: the Cut is a property too).
    func testReplaceLayerClip() {
        var s = Fixtures.richShow()
        XCTAssertFalse(s.replaceLayerClip("l2", with: "nope"))
        XCTAssertFalse(s.replaceLayerClip("nolayer", with: "c1"))
        let before = s.seats[0].outputs[0].layers[1]
        XCTAssertNotNil(before.cut)
        for target in ["c3", "c1"] {
            XCTAssertTrue(s.replaceLayerClip("l2", with: target))
            let l = s.seats[0].outputs[0].layers[1]
            XCTAssertEqual(l.clipID, target)
            XCTAssertEqual(l.cut, before.cut, "the Cut stays (\(target))")
            XCTAssertEqual(l.look, before.look, "every other property is kept")
        }
        XCTAssertEqual(s.clips.count, 3, "no movie entry is added")
        XCTAssertEqual(Fixtures.problems(s), [])
        XCTAssertTrue(s.replaceLayerClip("l2", with: "c1"), "same movie is a no-op that succeeds")
        // a layer without a Cut stays without one
        XCTAssertTrue(s.replaceLayerClip("l1", with: "c2"))
        XCTAssertNil(s.seats[0].outputs[0].layers[0].cut)
    }

    // C-9b Replacing a layer's movie keeps EVERY property of the layer (regression: Akira 2026-12-05 saw them vanish).
    func testReplaceLayerClipKeepsEveryProperty() {
        var s = Fixtures.richShow()
        s.clips.append(Clip(id: "c9", path: "/m/new.mov"))
        var l = s.seats[0].outputs[0].layers[1]
        l.opacity = 0.37; l.visible = false; l.name = "My layer"; l.mask = "/m/mask.png"; l.maskInvert = true
        l.look.posX = 0.2; l.look.posY = -0.1; l.look.scale = 1.4; l.look.rotation = 12
        s.seats[0].outputs[0].layers[1] = l
        let before = l
        for target in ["c9", "c3", "c1"] {
            XCTAssertTrue(s.replaceLayerClip("l2", with: target))
            var a = s.seats[0].outputs[0].layers[1]
            XCTAssertEqual(a.clipID, target)
            a.clipID = before.clipID
            XCTAssertEqual(a, before, "everything but the movie is kept (\(target))")
        }
        XCTAssertEqual(s.seats[0].outputs[0].layers[0].opacity, 0.5)
    }

    // C-9c The same through the app's own entry points (menu, popover, drag all call setLayerClip), including
    // everything that runs after the show changes (mesh follow, selection).
    func testSetLayerClipKeepsPropertiesInTheApp() {
        UserDefaults.standard.set("dark", forKey: "ui.theme")   // the theme lookup needs NSApp otherwise
        let m = AppModel(opts: Options(["SyncPlayer"]))
        var s = Fixtures.richShow()
        s.clips.append(Clip(id: "c9", path: "/m/new.mov"))
        s.seats[0].outputs[0].layers[1].look.posX = 0.2
        s.seats[0].outputs[0].layers[1].look.scale = 1.4
        m.show = s
        let before = m.show.seats[0].outputs[0].layers[1]
        m.setLayerClip("l2", "c9")
        let a = m.show.seats[0].outputs[0].layers[1]
        XCTAssertEqual(a.clipID, "c9")
        XCTAssertEqual(a.cut, before.cut, "the layer's Cut is kept")
        XCTAssertEqual(a.look, before.look)
        XCTAssertEqual(a.folder, before.folder)
        XCTAssertEqual(a.opacity, before.opacity)
    }

    // C-9d One Footage entry per file: reuse on import, and merge duplicates when a show opens.
    func testOneFootageEntryPerFile() {
        var s = Fixtures.richShow()
        let n = s.clips.count
        XCTAssertEqual(s.clipReusing(path: "/m/a.mov"), "c1", "an existing entry is reused")
        XCTAssertEqual(s.clips.count, n)
        let fresh = s.clipReusing(path: "/m/z.mov")
        XCTAssertEqual(s.clips.count, n + 1)
        XCTAssertEqual(s.clipReusing(path: "/m/z.mov"), fresh)
        // a Cut belongs to its layer, so the entry of a movie whose layer has a Cut is reused too
        XCTAssertEqual(s.clipReusing(path: "/m/b.mov"), "c2")
        // duplicates: layers, audio and loop follow the kept entry
        var d = Fixtures.richShow()
        d.clips.append(Clip(id: "c7", path: "/m/a.mov"))
        d.seats[0].outputs[0].layers[0].clipID = "c7"
        d.seats[0].audioClip = "c7"
        d.loopClip = "c7"
        XCTAssertTrue(d.mergeDuplicateClips())
        XCTAssertNil(d.clip("c7"))
        XCTAssertEqual(d.seats[0].outputs[0].layers[0].clipID, "c1")
        XCTAssertEqual(d.seats[0].audioClip, "c1"); XCTAssertEqual(d.loopClip, "c1")
        XCTAssertNotNil(d.seats[0].outputs[0].layers[1].cut, "the layers keep their Cuts")
        XCTAssertEqual(Fixtures.problems(d), [])
        XCTAssertFalse(d.mergeDuplicateClips(), "nothing left to merge")
    }

    // C-9e Layers / Footage lists always keep an empty row in view: it is the blank area for the click and the box.
    func testListsKeepABlankArea() {
        for rows in [0, 1, 2, 5, 12, 40] {
            let h = ListLayout.height(rows: rows, max: 12)
            let shown = min(max(rows, 2), 12)
            XCTAssertGreaterThanOrEqual(h, CGFloat(shown + 1) * 28, "room for the rows and one empty row (\(rows))")
            XCTAssertGreaterThanOrEqual(ListLayout.emptyRow(listHeight: h, rows: shown), 28)
        }
        // a list dragged taller than its rows: the empty row grows to the bottom
        XCTAssertEqual(ListLayout.emptyRow(listHeight: 400, rows: 3), 400 - 3 * 28 - 14)
        // more rows than fit: the empty row stays 28 (it is at the end of the scroll)
        XCTAssertEqual(ListLayout.emptyRow(listHeight: 200, rows: 30), 28)
    }

    // C-9f A box over 3 layer rows picks all 3 (regression: Layers kept only one while Footage picked all).
    func testBandPicksEveryLayerRowItTouches() {
        UserDefaults.standard.set("dark", forKey: "ui.theme")
        let m = AppModel(opts: Options(["SyncPlayer"]))
        var s = Fixtures.richShow()
        var o = s.seats[0].outputs[0]
        o.layers = ["l1", "l2", "l5", "l6"].map { id in var l = Layer(clipID: "c1"); l.id = id; return l }
        s.seats[0].outputs[0] = o
        m.show = s
        m.selectedOutput = o.id
        let rows = m.layersInListOrder.map(\.id)
        XCTAssertEqual(rows.count, 4)
        for (i, id) in rows.enumerated() { m.layerRowFrames[id] = CGRect(x: 0, y: CGFloat(i) * 28, width: 200, height: 28) }
        m.applyBandHit(layers: true, rect: CGRect(x: 10, y: 5, width: 50, height: 70))   // touches rows 0...2
        XCTAssertEqual(m.layerPicks, Set(rows[0...2]), "three rows picked, not one")
        XCTAssertEqual(m.selectedLayer, rows[0])
        // several picked = nothing selected for Properties / the frame / the Slice editor
        XCTAssertTrue(m.multipleLayersPicked); XCTAssertNil(m.selectedLayerIndex); XCTAssertNil(m.selectedLook)
        // a smaller box shrinks the picks; a box over one row leaves a single selection
        m.applyBandHit(layers: true, rect: CGRect(x: 10, y: 5, width: 50, height: 10))
        XCTAssertTrue(m.layerPicks.isEmpty); XCTAssertEqual(m.selectedLayer, rows[0])
        XCTAssertFalse(m.multipleLayersPicked); XCTAssertNotNil(m.selectedLayerIndex, "one picked: its properties show")
        // a box over nothing clears
        m.applyBandHit(layers: true, rect: CGRect(x: 10, y: 500, width: 5, height: 5))
        XCTAssertNil(m.selectedLayer); XCTAssertTrue(m.layerPicks.isEmpty)
    }

    // C-9g A show may have no movie at all (Akira 2026-12-06): it saves, reads back, is served to followers and
    // keeps its Seats and Screens; a Layer-less Screen is fine.
    func testShowWithoutAnyClip() throws {
        var s = Fixtures.richShow()
        s.clips = []; s.loopClip = nil
        for k in s.seats.indices {
            s.seats[k].audioClip = nil
            for o in s.seats[k].outputs.indices { s.seats[k].outputs[o].layers = [] }
        }
        let d = try XCTUnwrap(ShowStore.encode(s))
        let back = try JSONDecoder().decode(Show.self, from: d)
        XCTAssertTrue(back.clips.isEmpty)
        XCTAssertEqual(back.seats.map(\.id), s.seats.map(\.id))
        XCTAssertEqual(back.seats[0].outputs.count, 2, "the Screens stay")
        XCTAssertNotNil(ShowShare.payload(for: back), "served to followers")
        var again = back
        XCTAssertFalse(again.mergeDuplicateClips())
        XCTAssertEqual(Fixtures.problems(back), [])
    }

    // C-9h The same movie is one Footage entry however its path is written (regression: Akira 2026-12-06 saw it twice).
    func testSameMovieIsOneEntryWhateverThePath() {
        var s = Fixtures.richShow()
        let n = s.clips.count
        XCTAssertEqual(s.clipReusing(path: "/m/./a.mov"), "c1")
        XCTAssertEqual(s.clipReusing(path: "/m/x/../a.mov"), "c1")
        XCTAssertEqual(s.clips.count, n)
        s.clips.append(Clip(id: "c8", path: "/m//a.mov"))
        s.clips.append(Clip(id: "c9", path: "/m/../m/a.mov"))
        s.seats[0].outputs[0].layers[0].clipID = "c9"
        XCTAssertTrue(s.mergeDuplicateClips())
        XCTAssertEqual(s.clips.count, n)
        XCTAssertEqual(s.seats[0].outputs[0].layers[0].clipID, "c1", "a layer on either duplicate follows the kept entry")
        XCTAssertEqual(Fixtures.problems(s), [])
    }

    // C-9j A movie dragged from Footage onto the preview becomes a new Layer at the drop point (a picked movie takes all picked).
    func testDropFootageOnPreviewAddsLayerAtPoint() {
        UserDefaults.standard.set("dark", forKey: "ui.theme")
        let m = AppModel(opts: Options(["SyncPlayer"]))
        var s = Fixtures.richShow()
        s.seats[0].outputs[0].layers = []
        m.show = s
        m.selectedOutput = s.seats[0].outputs[0].id
        let before = m.editOutputs[m.editOutputIndex!].layers.count
        XCTAssertTrue(m.dropClipsOnPreview(["c1"], at: CGPoint(x: 0.25, y: -0.1)))
        var layers = m.editOutputs[m.editOutputIndex!].layers
        XCTAssertEqual(layers.count, before + 1)
        XCTAssertEqual(layers.last?.clipID, "c1")
        XCTAssertEqual(layers.last?.look.posX ?? 9, 0.25, accuracy: 1e-9)
        XCTAssertEqual(layers.last?.look.posY ?? 9, -0.1, accuracy: 1e-9)
        XCTAssertEqual(m.selectedLayer, layers.last?.id)
        // dropped far outside the picture: kept at the edge
        XCTAssertTrue(m.dropClipsOnPreview(["c1"], at: CGPoint(x: 3, y: -3)))
        layers = m.editOutputs[m.editOutputIndex!].layers
        XCTAssertEqual(layers.last?.look.posX ?? 9, 0.5, accuracy: 1e-9)
        XCTAssertEqual(layers.last?.look.posY ?? 9, -0.5, accuracy: 1e-9)
        XCTAssertFalse(m.dropClipsOnPreview(["nope"], at: .zero), "an unknown movie adds nothing")
    }

    // C-9k Delete on a layer picked in the preview: asks by default (Settings / "don't ask again" turn it off), and ⌘Z brings it back.
    func testDeletingTheSelectedLayerAsksByDefaultAndUndoes() {
        UserDefaults.standard.set("dark", forKey: "ui.theme")
        let m = AppModel(opts: Options(["SyncPlayer"]))
        XCTAssertTrue(m.asks(.layer), "the layer deletion question is on by default")
        var s = Fixtures.richShow()
        var o = s.seats[0].outputs[0]
        o.layers = ["l1", "l2"].map { id in var l = Layer(clipID: "c1"); l.id = id; return l }
        s.seats[0].outputs[0] = o
        m.show = s
        m.selectedOutput = o.id
        m.setAsks(.layer, false)   // as if "don't ask again" were ticked (the alert itself cannot run in a test)
        defer { m.setAsks(.layer, true) }
        m.selectedLayer = "l1"
        Thread.sleep(forTimeInterval: 0.9)   // changes within 0.7 s are one undo step: keep the setup apart from the deletion
        m.removeLayer()
        XCTAssertEqual(m.editOutputs[m.editOutputIndex!].layers.map(\.id), ["l2"])
        m.undoShow()
        XCTAssertEqual(Set(m.editOutputs[m.editOutputIndex!].layers.map(\.id)), ["l1", "l2"], "undo brings the layer back")
    }

    // C-9l List keys: ⌘A all rows, ⇧↑↓ extend, Esc deselect, ⌘C in Footage then ⌘V in Layers adds layers.
    func testListKeysSelectAllExtendDeselectAndCopyFootageToLayers() {
        UserDefaults.standard.set("dark", forKey: "ui.theme")
        let m = AppModel(opts: Options(["SyncPlayer"]))
        var s = Fixtures.richShow()
        var o = s.seats[0].outputs[0]
        o.layers = ["l1", "l2", "l3"].map { id in var l = Layer(clipID: "c1"); l.id = id; return l }
        s.seats[0].outputs[0] = o
        m.show = s
        m.selectedOutput = o.id
        let rows = m.layersInListOrder.map(\.id)
        XCTAssertEqual(rows.count, 3)
        m.selectedLayer = rows[0]
        m.selectAllRows(layers: true)
        XCTAssertEqual(m.layerPicks, Set(rows), "⌘A picks every layer")
        m.deselectRows(layers: true)
        XCTAssertNil(m.selectedLayer); XCTAssertTrue(m.layerPicks.isEmpty)
        // ⇧↓ twice from the first row picks three rows; ⇧↑ gives one back
        m.selectedLayer = rows[0]
        m.extendRows(layers: true, 1); XCTAssertEqual(m.layerPicks, Set(rows[0...1]))
        m.extendRows(layers: true, 1); XCTAssertEqual(m.layerPicks, Set(rows[0...2]))
        m.extendRows(layers: true, -1); XCTAssertEqual(m.layerPicks, Set(rows[0...1]))
        // Footage: ⌘A all clips, ⌘C then ⌘V in Layers = one new layer per clip
        m.selectAllRows(layers: false)
        let clips = m.clipsInListOrder.map(\.id)
        XCTAssertEqual(m.clipPicks, Set(clips))
        m.copyClips()
        let before = m.editOutputs[m.editOutputIndex!].layers.count
        m.pasteLayers()
        XCTAssertEqual(m.editOutputs[m.editOutputIndex!].layers.count, before + clips.count)
    }

    // C-9i Open Recent Show: newest first, one row per file, rows told apart by their time (and folder when equal).
    func testRecentShowsList() {
        UserDefaults.standard.removeObject(forKey: "recentShows")
        let t0 = Date(timeIntervalSince1970: 1_800_000_000)
        _ = RecentShows.note("/a/show.syncshow", at: t0)
        _ = RecentShows.note("/b/show.syncshow", at: t0.addingTimeInterval(3600))
        let all = RecentShows.note("/a/show.syncshow", at: t0.addingTimeInterval(7200))   // opened again: moves up
        XCTAssertEqual(all.map(\.path), ["/a/show.syncshow", "/b/show.syncshow"])
        let titles = RecentShows.titles(all)
        XCTAssertEqual(Set(titles).count, 2, "same name, told apart by the time")
        XCTAssertTrue(titles[0].hasPrefix("show — "))
        XCTAssertTrue(titles[0].range(of: #"\d{4}-\d{2}-\d{2} \d{2}:\d{2}"#, options: .regularExpression) != nil)
        // equal names and equal minutes: the folder is added
        let same = RecentShows.titles([.init(path: "/a/s.syncshow", at: t0), .init(path: "/b/s.syncshow", at: t0)])
        XCTAssertTrue(same[0].hasSuffix("(a)") && same[1].hasSuffix("(b)"))
        for i in 0..<30 { _ = RecentShows.note("/x/\(i).syncshow") }
        XCTAssertEqual(RecentShows.load().count, RecentShows.limit)
        UserDefaults.standard.removeObject(forKey: "recentShows")
    }

    // C-10 Mesh that follows the outline: right size, inside the picture, edge on the outline.
    func testMeshFitNodes() throws {
        var c = Fixtures.rect(); c.shape = Fixtures.roundShape(16)
        for n in [2, 4, 8] {
            let nodes = try XCTUnwrap(MeshFit.nodes(for: c, cols: n, rows: n))
            XCTAssertEqual(nodes.count, (n + 1) * (n + 1) * 2)
            XCTAssertTrue(nodes.allSatisfy { $0 >= 0 && $0 <= 1 && $0.isFinite }, "n=\(n)")
            XCTAssertEqual(MeshFit.trouble(c, nodes: nodes, cols: n, rows: n), 0, "a round shape is covered cleanly (n=\(n))")
        }
        XCTAssertNil(MeshFit.nodes(for: Fixtures.rect(), cols: 4, rows: 4), "no outline")
        var inv = c; inv.invert = true
        XCTAssertNil(MeshFit.nodes(for: inv, cols: 4, rows: 4), "inverted outline")
        XCTAssertNil(MeshFit.nodes(for: c, cols: 1, rows: 4))
        XCTAssertEqual(MeshFit.trouble(c, nodes: [0, 0], cols: 4, rows: 4), 0, "wrong size = nothing to report")
    }

    // C-11 A deep notch cannot be covered by one lattice: the panel's warning count is above 0.
    func testMeshFitWarnsOnDeepU() throws {
        var c = Fixtures.rect(); c.shape = Fixtures.deepU()
        let nodes = try XCTUnwrap(MeshFit.nodes(for: c, cols: 6, rows: 6))
        XCTAssertGreaterThan(MeshFit.trouble(c, nodes: nodes, cols: 6, rows: 6), 0)
    }

    // C-11b Fit then release brings the points and handles from before the fit back; the mesh size change forgets them.
    func testMeshFitRelease() throws {
        var d = DisplaySettings()
        d.mesh = Array(repeating: 0, count: d.meshPointCount * 2); d.mesh[4] = 0.05; d.mesh[5] = -0.02
        d.meshTan = Array(repeating: 0.01, count: d.meshPointCount * 4)
        let before = d
        d.releaseMeshFit()
        XCTAssertEqual(d, before, "release without a fit does nothing")
        d.startMeshFit()
        XCTAssertTrue(d.meshFitOn); XCTAssertTrue(d.mesh.isEmpty, "the points start from the outline")
        XCTAssertEqual(d.meshPre, before.mesh)
        d.startMeshFit()   // already on: no change (the saved moves are not overwritten by the empty ones)
        XCTAssertEqual(d.meshPre, before.mesh)
        d.meshFit = [0, 0]
        d.releaseMeshFit()
        XCTAssertFalse(d.meshFitOn); XCTAssertEqual(d.mesh, before.mesh); XCTAssertEqual(d.meshTan, before.meshTan)
        XCTAssertTrue(d.meshFit.isEmpty); XCTAssertTrue(d.meshPre.isEmpty); XCTAssertTrue(d.meshTanPre.isEmpty)
        // a mesh size change while fitted forgets the saved moves (they would not fit the new lattice)
        d.startMeshFit(); d.setMeshSize(3)
        XCTAssertTrue(d.meshPre.isEmpty)
        d.releaseMeshFit()
        XCTAssertTrue(d.mesh.isEmpty)
        // saved and read back, and an old file without the keys reads as nothing saved
        var e = DisplaySettings(); e.mesh = Array(repeating: 0.1, count: e.meshPointCount * 2); e.startMeshFit()
        let back = try JSONDecoder().decode(DisplaySettings.self, from: JSONEncoder().encode(e))
        XCTAssertEqual(back, e)
        let old = try JSONDecoder().decode(DisplaySettings.self, from: Data("{\"meshFitOn\":true}".utf8))
        XCTAssertTrue(old.meshPre.isEmpty)
    }

    // C-12 The outline polyline is counter-clockwise whichever way the points were given.
    func testOutlineWinding() {
        var c = Fixtures.rect(); c.shape = Fixtures.roundShape(8)
        func area(_ p: [SIMD2<Double>]) -> Double {
            var a = 0.0; for i in p.indices { let q = p[(i + 1) % p.count]; a += p[i].x * q.y - q.x * p[i].y }; return a / 2
        }
        let a1 = area(MeshFit.outline(c))
        c.shape.reverse()
        let a2 = area(MeshFit.outline(c))
        XCTAssertGreaterThan(a1, 0); XCTAssertGreaterThan(a2, 0)
        XCTAssertEqual(a1, a2, accuracy: 1e-9)
    }

    // C-13 The warp starts from a fitted picture, never outside the Screen.
    func testFitCorners() {
        let wide = 16.0 / 9, tall = 9.0 / 16, four3 = 4.0 / 3
        let cases: [(Double, Double)] = [(wide, wide), (wide, four3), (tall, wide), (1, 1), (0, 1), (1, 0)]
        for (view, video) in cases {
            let c = Warp.fitCorners(viewAspect: view, videoAspect: video)
            XCTAssertEqual(c.count, 8)
            XCTAssertTrue(c.allSatisfy { $0 >= -1e-9 && $0 <= 1 + 1e-9 }, "\(view) \(video)")
            if view > 0 && video > 0 {
                let w = (c[2] - c[0]) * view, h = (c[5] - c[1])
                XCTAssertEqual(w / h, video, accuracy: 1e-9, "the picture keeps its shape")
            }
        }
        var s = DisplaySettings()
        XCTAssertEqual(Warp.corners(s, viewAspect: 1, videoAspect: 1), Warp.fitCorners(viewAspect: 1, videoAspect: 1))
        s.corners = [0, 0, 1, 0, 1, 1, 0, 1]
        XCTAssertEqual(Warp.corners(s, viewAspect: 2, videoAspect: 1), s.corners)
    }

    // C-14 The corner-pin map and its inverse agree, for a square and for a slanted quad.
    func testHomographyRoundTrip() {
        let quads: [[Double]] = [[0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0], [0.1, 0.1, 0.9, 0.2, 0.8, 0.9, 0.2, 0.7]]
        let probes: [(Double, Double)] = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.5, 0.5), (0.2, 0.9)]
        for q in quads {
            let h = Warp.Homography(q)
            for (u, v) in probes {
                let p = h.map(u, v)
                let b = h.unmap(p.x, p.y)
                XCTAssertNotNil(b)
                XCTAssertEqual(b!.x, u, accuracy: 1e-9); XCTAssertEqual(b!.y, v, accuracy: 1e-9)
            }
            let c0 = h.map(0, 0)
            XCTAssertEqual(c0.x, q[0], accuracy: 1e-12); XCTAssertEqual(c0.y, q[1], accuracy: 1e-12)
            let c2 = h.map(1, 1)
            XCTAssertEqual(c2.x, q[4], accuracy: 1e-12); XCTAssertEqual(c2.y, q[5], accuracy: 1e-12)
        }
    }

    // Closed paths (2026-12-04): only closed paths cut; several paths; old files read as one closed path.
    func testClosedPathsOnly() throws {
        var c = Fixtures.rect()
        c.shape = Fixtures.roundShape(6)
        XCTAssertTrue(c.isClosed)
        XCTAssertEqual(c.closedPaths.count, 1)
        c.shapeOpen = true                              // an open path does not cut
        XCTAssertTrue(c.closedPaths.isEmpty)
        XCTAssertEqual(c.shapeKey, "")
        c.shapeOpen = false
        c.more = [CutPath(points: Fixtures.roundShape(5), open: false), CutPath(points: Fixtures.roundShape(4), open: true)]
        XCTAssertEqual(c.closedPaths.count, 2)          // the second further path is open
        XCTAssertEqual(c.pathCount, 3)
        let k = c.shapeKey
        c.more[0].points[0].x += 0.01
        XCTAssertNotEqual(k, c.shapeKey)
    }

    func testPathsJSONRoundTripAndLegacy() throws {
        var c = Fixtures.rect()
        c.shape = Fixtures.roundShape(6)
        let plain = String(data: try JSONEncoder().encode(c), encoding: .utf8)!
        XCTAssertFalse(plain.contains("\"paths\""))     // one closed path: the file looks as before
        XCTAssertFalse(plain.contains("\"open\""))
        c.more = [CutPath(points: Fixtures.roundShape(4), open: false)]
        c.shapeOpen = false
        let back = try JSONDecoder().decode(Cut.self, from: try JSONEncoder().encode(c))
        XCTAssertEqual(back, c)
        var o = Fixtures.rect(); o.shape = Fixtures.roundShape(3); o.shapeOpen = true
        let ob = try JSONDecoder().decode(Cut.self, from: try JSONEncoder().encode(o))
        XCTAssertTrue(ob.shapeOpen)
        XCTAssertTrue(ob.closedPaths.isEmpty)
        let old = try JSONDecoder().decode(Cut.self, from: Data(#"{"id":"k","shape":[{"x":0,"y":0},{"x":1,"y":0},{"x":1,"y":1}]}"#.utf8))
        XCTAssertTrue(old.isClosed)                      // a file from before: its one shape is a closed path
    }

    func testNormalizeAndFit() {
        var c = Cut(id: "n", name: "n", x: 0, y: 0, w: 1, h: 1)
        c.shape = []
        c.more = [CutPath(points: [CutPoint(0.2, 0.2), CutPoint(0.4, 0.2), CutPoint(0.4, 0.4)], open: false),
                  CutPath(points: [CutPoint(0.6, 0.6), CutPoint(0.8, 0.6), CutPoint(0.8, 0.9)], open: false),
                  CutPath(points: [], open: true)]
        c.normalizePaths()
        XCTAssertEqual(c.shape.count, 3)                 // the first further path moved up
        XCTAssertEqual(c.more.count, 1)                  // the empty open path is gone
        c.fitRectToShape()                               // the box of both closed paths
        XCTAssertEqual(c.x, 0.2, accuracy: 1e-9); XCTAssertEqual(c.w, 0.6, accuracy: 1e-9)
        XCTAssertEqual(c.y, 0.2, accuracy: 1e-9); XCTAssertEqual(c.h, 0.7, accuracy: 1e-9)
    }

    // The frame can go back to the whole movie after "fit the frame to the shape"; the outline stays in place in the movie.
    func testResetRectToFrame() {
        var c = Cut(id: "k", name: "k", x: 0, y: 0, w: 1, h: 1)
        c.shape = [CutPoint(0.2, 0.3), CutPoint(0.6, 0.3), CutPoint(0.6, 0.8), CutPoint(0.2, 0.8)]
        let before = c.shape.map { (c.x + $0.x * c.w, c.y + $0.y * c.h) }
        c.fitRectToShape()
        XCTAssertNotEqual(c.w, 1)
        c.resetRectToFrame()
        XCTAssertEqual(c.x, 0); XCTAssertEqual(c.y, 0); XCTAssertEqual(c.w, 1); XCTAssertEqual(c.h, 1)
        for (a, b) in zip(before, c.shape.map { ($0.x, $0.y) }) { XCTAssertEqual(a.0, b.0, accuracy: 1e-9); XCTAssertEqual(a.1, b.1, accuracy: 1e-9) }
    }

    // The Cut paths on the preview: a point of the cut's picture goes to the window and the inverse brings it back
    // (so a dragged point lands under the pointer), also through a corner pin and a mesh.
    func testCutPathMapRoundTrip() {
        var look = DisplaySettings()
        func check(_ look: DisplaySettings, _ label: String) {
            let ctx = CutPathOverlay.Context(clipID: "c", cut: Fixtures.rect(), look: look, viewAspect: 16.0 / 9, videoAspect: 16.0 / 9)
            let m = CutPathOverlay.Map(ctx)
            for (x, y) in [(0.2, 0.3), (0.8, 0.9), (0.5, 0.5), (0.1, 0.7)] {
                let b = m.inverse(m.forward(x, y))
                XCTAssertEqual(b.x, x, accuracy: 2e-3, label)
                XCTAssertEqual(b.y, y, accuracy: 2e-3, label)
            }
        }
        check(look, "plain")
        look.corners = [0.1, 0.1, 0.9, 0.15, 0.85, 0.9, 0.15, 0.8]
        check(look, "corner pin")
        look.rotation = 20; look.scale = 0.7; look.posX = 0.05
        check(look, "placed")
        look.setMeshSize(3)
        look.mesh = (0..<look.meshPointCount * 2).map { 0.01 * Double($0 % 3) }
        check(look, "mesh")
    }
}

/// Editing another seat's screens from this Mac (Akira 2026-12-04 / 12-05): every change is written to the
/// seat that is shown, and the pictures its layers need are decoded here so the Preview shows them.
final class EditOtherSeatTests: XCTestCase {
    private func model() -> AppModel {
        UserDefaults.standard.set("dark", forKey: "ui.theme")
        let m = AppModel(opts: Options(["SyncPlayer"]))
        var s = Fixtures.richShow()
        s.clips.append(Clip(id: "c9", path: "/m/new.mov"))
        m.show = s
        return m
    }

    // E-1 A layer added while seat B is shown goes to seat B, not to this Mac's seat A.
    func testAddLayerGoesToTheShownSeat() {
        let m = model()
        let aBefore = m.show.seats[0]
        m.viewSeat("sB")
        XCTAssertTrue(m.isViewingOtherSeat)
        XCTAssertEqual(m.selectedOutput, "o3")
        m.addLayer(clip: "c9")
        XCTAssertEqual(m.show.seats[1].outputs[0].layers.last?.clipID, "c9")
        XCTAssertEqual(m.show.seats[0], aBefore, "this Mac's seat is not touched")
        XCTAssertEqual(m.selectedOutputConfig?.layers.last?.clipID, "c9", "the Preview and the Layers list read the shown seat")
        XCTAssertTrue(m.layersInListOrder.contains { $0.clipID == "c9" })
        XCTAssertEqual(m.selectedLayerIndex.map { m.editOutputs[$0.o].layers[$0.l].clipID }, "c9")
    }

    // E-2 The Preview needs the picture of a clip only the shown seat uses: it is opened while shown, dropped after.
    func testShownSeatClipsAreDecodedHere() {
        let m = model()
        XCTAssertNil(m.transport.frames["c9"])
        m.viewSeat("sB")
        m.addLayer(clip: "c9")
        XCTAssertNotNil(m.transport.frames["c9"], "the master decodes the clip that only seat B uses")
        XCTAssertFalse(m.transport.order.contains("c9"), "but it does not become one of this Mac's clips")
        m.viewSeat(nil)
        XCTAssertNil(m.transport.frames["c9"], "back on this Mac's own seat it is closed again")
        XCTAssertFalse(m.isViewingOtherSeat)
    }

    // E-3 Footage added while another seat is shown also lands there (the Footage + path).
    func testAddedFootageLayerGoesToTheShownSeat() {
        let m = model()
        m.viewSeat("sB")
        m.addLayers(clips: ["c1", "c2"])
        XCTAssertEqual(m.show.seats[1].outputs[0].layers.suffix(2).map(\.clipID).sorted(), ["c1", "c2"])
        XCTAssertEqual(m.show.seats[0].outputs[0].layers.count, 2)
        XCTAssertEqual(m.editOutputs[0].layers.count, m.show.seats[1].outputs[0].layers.count)
    }

    // E-4 On this Mac's own seat nothing changed: edits and the own windows' index agree.
    func testOwnSeatUnchanged() {
        let m = model()
        XCTAssertEqual(m.editOutputIndex, m.selectedOutputIndex)
        XCTAssertEqual(m.editOutputs, m.show.outputs)
        m.addLayer(clip: "c9")
        XCTAssertEqual(m.show.seats[0].outputs[0].layers.last?.clipID, "c9")
    }

    // E-6 The sound controls follow the shown seat: another seat's clip / switch / volume / device are written to that seat only.
    func testAudioControlsWriteTheShownSeat() {
        let m = model()
        m.viewSeat("sB")
        m.setAudio(true)
        let bClip = Show.layerClipIDs(of: m.show.seats[1]).last!
        m.setAudioClip(bClip)
        m.setAudioVolume(0.4)
        m.setAudioDevice("dev-x")
        XCTAssertEqual(m.viewAudioClip, bClip)
        XCTAssertTrue(m.viewAudioOn)
        XCTAssertEqual(m.viewAudioVolume, 0.4, accuracy: 1e-9)
        XCTAssertEqual(m.viewAudioDevice, "dev-x")
        let b = m.show.seats[1]
        XCTAssertEqual([b.audioClip, b.audioDevice], [bClip, "dev-x"])
        XCTAssertEqual(b.audioOn, true)
        XCTAssertEqual(m.show.seats[0].audioClip, "c1", "own seat untouched")
        XCTAssertNil(m.show.seats[0].audioDevice)
        XCTAssertEqual(m.show.seats[0].audioVolume, 0.8)
        m.viewSeat(nil)
        XCTAssertNotEqual(m.viewAudioClip, bClip)
        XCTAssertNil(m.viewAudioDevice)
    }

    // E-7 Sound comes only from clips on a layer of the seat: the menu lists those, a clip that left the layers falls back.
    func testSoundOnlyFromLayerClips() {
        let m = model()
        let a = m.show.seats[0]
        let ids = Show.layerClipIDs(of: a)
        XCTAssertFalse(ids.isEmpty)
        var s = a
        s.audioClip = "not-on-a-layer"
        XCTAssertEqual(Show.soundClip(of: s), ids.first, "footage-only clip is not played")
        s.audioClip = ids.last
        XCTAssertEqual(Show.soundClip(of: s), ids.last)
        s.outputs = []
        XCTAssertNil(Show.soundClip(of: s), "no layer, no sound")
        XCTAssertEqual(m.viewAudioChoices.map(\.id), ids)
        m.viewSeat("sB")
        XCTAssertEqual(m.viewAudioChoices.map(\.id), Show.layerClipIDs(of: m.show.seats[1]))
    }

    // E-11 Several sounds: one row per movie, each with its own volume / output / mute; only movies on the seat's layers play;
    // the first row is also written to the single-sound fields (older versions).
    func testSeveralSounds() throws {
        let m = model()
        let ids = Show.layerClipIDs(of: m.show.seat)
        XCTAssertGreaterThanOrEqual(ids.count, 2)
        XCTAssertEqual(m.viewSounds.map(\.clip), [ids[0]], "before a list: the one chosen sound")
        XCTAssertTrue(m.addSound())
        XCTAssertEqual(m.viewSounds.map(\.clip), [ids[0], ids[1]])
        m.updateSound(ids[0]) { $0.volume = 0.8; $0.device = "spk-1" }
        m.updateSound(ids[1]) { $0.volume = 0.5; $0.device = "spk-2"; $0.muted = true }
        XCTAssertEqual(m.viewSounds.map(\.level), [0.8, 0.5])
        XCTAssertEqual(m.viewSounds.map(\.device), ["spk-1", "spk-2"])
        XCTAssertEqual(m.viewSounds.map { $0.muted == true }, [false, true])
        let a = m.show.seats[0]
        XCTAssertEqual([a.audioClip, a.audioDevice], [ids[0], "spk-1"])
        XCTAssertEqual(a.audioVolume, 0.8)
        m.setSoundClip(ids[1], to: ids[0])   // the other row already has it: nothing changes
        XCTAssertEqual(m.viewSounds.map(\.clip), [ids[0], ids[1]])
        m.removeSound(ids[0])
        XCTAssertEqual(m.viewSounds.map(\.clip), [ids[1]])
        XCTAssertEqual(m.show.seats[0].audioClip, ids[1], "the first row is mirrored")
        m.removeSound(ids[1])
        XCTAssertEqual(m.viewSounds, [], "an empty list is no sound, not the first movie")
        // Only movies on the seat's layers play.
        var seat = m.show.seat
        seat.sounds = [SeatSound(clip: ids[0]), SeatSound(clip: "not-on-a-layer")]
        XCTAssertEqual(Show.sounds(of: seat).map(\.clip), [ids[0]])
    }

    // E-12 The list of sounds is saved and read back; a bad list is made safe; a seat without one reads as "not set".
    func testSoundsAreSaved() throws {
        var seat = Seat(name: "A")
        seat.sounds = [SeatSound(clip: "c1", volume: 0.25, device: "dev", muted: true), SeatSound(clip: "c2")]
        let back = try JSONDecoder().decode(Seat.self, from: JSONEncoder().encode(seat))
        XCTAssertEqual(back.sounds, seat.sounds)
        let bad = SeatSound.cleaned([SeatSound(clip: "c1", volume: 7), SeatSound(clip: "c1", volume: 0.1), SeatSound(clip: ""),
                                     SeatSound(clip: "c2", volume: -1, device: "", muted: false)])
        XCTAssertEqual(bad, [SeatSound(clip: "c1", volume: 1), SeatSound(clip: "c2", volume: 0)])
        let old = try JSONDecoder().decode(Seat.self, from: Data(#"{"name":"A","audioClip":"c1"}"#.utf8))
        XCTAssertNil(old.sounds)
    }

    // E-8 A Pi box that names no seat goes to a free seat; a box already alone in its seat stays.
    func testBoxWithoutSeatGoesToFreeSeat() {
        let m = model()
        m.isMaster = true   // master is in seat A
        func box(_ seat: String?, chosen: Bool?) -> Master.Peer {
            Master.Peer(name: "box-1", ver: "x", err: nil, warn: nil, file: nil, seat: seat, seatChosen: chosen, os: "linux", at: 0)
        }
        m.autoSeatPeers([box("", chosen: false)])
        XCTAssertEqual(m.seatAssign["box-1"], "B", "no seat named: the free seat")
        m.seatAssign = [:]
        m.autoSeatPeers([box("B", chosen: false)])
        XCTAssertNil(m.seatAssign["box-1"], "alone in its seat: stays")
        m.autoSeatPeers([box("A", chosen: false)])
        XCTAssertEqual(m.seatAssign["box-1"], "B", "in the master's seat: moved to the free one")
    }

    // E-9 The Screens row names the machines in a seat; this Mac is in its own seat only.
    func testDeviceNamesInSeat() {
        let m = model()
        m.isMaster = true
        XCTAssertEqual(m.deviceNames(inSeat: m.show.seat.name), [m.opts.name])
        XCTAssertEqual(m.deviceNames(inSeat: "B"), [])
    }

    // E-10 A one-screen device plays the picked screen of its seat, else the first; a new seat starts at its first screen.
    func testOneScreenDeviceScreen() {
        let m = model()
        m.isMaster = true
        var o4 = OutputConfig(name: "Screen 2"); o4.id = "o4"
        m.show.seats[1].outputs.append(o4)
        XCTAssertEqual(m.screenOf(machine: "box-1", seat: "B")?.id, "o3", "not picked: the first screen")
        m.assignScreen(machine: "box-1", screen: o4)
        XCTAssertEqual(m.screenOf(machine: "box-1", seat: "B")?.id, "o4")
        XCTAssertNil(m.screenOf(machine: "box-1", seat: "nope"))
        m.assignSeat(machine: "box-1", seat: "B")
        XCTAssertEqual(m.screenOf(machine: "box-1", seat: "B")?.id, "o3", "a new seat starts at its first screen")
        var msg = Message(k: "b", s: nil)
        msg.ss = ["box-1": "o4"]
        XCTAssertEqual(Message.decode(msg.encoded())?.ss, ["box-1": "o4"])
    }

    // E-11 A seat in a menu carries its machines' names, or "free".
    func testSeatMenuTitle() {
        let m = model()
        m.isMaster = true
        let a = m.show.seats[0], b = m.show.seats[1]
        XCTAssertEqual(m.seatMenuTitle(a), "Seat「A」 — \(m.opts.name)")
        XCTAssertTrue(m.seatMenuTitle(b).hasPrefix("Seat「B」"))
        XCTAssertTrue(m.seatMenuTitle(b).hasSuffix("（空き）") || m.seatMenuTitle(b).hasSuffix("(free)"))
    }

    // E-12 A follower asks the master to move a machine (ping `mv`); the master takes each request once.
    func testFollowerAsksTheMasterToMoveAMachine() {
        let f = model()
        f.isMaster = false
        XCTAssertNil(f.activeMoveRequest)
        f.requestMove(machine: "iPhone .164", seat: "B")
        XCTAssertEqual(f.activeMoveRequest, ["iPhone .164", "B"])

        let m = model()
        m.isMaster = true
        let p = Master.Peer(name: "iPhone .164", ver: "1", err: nil, warn: nil, file: nil, seat: "A", moveReq: ["iPhone .164", "B"], at: 0)
        m.followMoveRequests([p])
        XCTAssertEqual(m.seatAssign["iPhone .164"], "B")
        m.seatAssign["iPhone .164"] = nil
        m.followMoveRequests([p])
        XCTAssertNil(m.seatAssign["iPhone .164"], "the same request is not taken twice")
    }

    // E-13 Seat edits on a follower are asked of the master (ping `rq`), which does them once per request.
    func testFollowerSeatEditsAreAskedOfTheMaster() {
        let m = model()
        m.isMaster = true
        let n = m.show.seats.count
        let a = m.show.seats[0].name
        func peer(_ r: [String]) -> Master.Peer { Master.Peer(name: "pro", ver: "1", err: nil, warn: nil, file: nil, seatReq: r, at: 0) }
        m.followSeatRequests([peer(["n1", "add", "", ""])])
        XCTAssertEqual(m.show.seats.count, n + 1)
        m.followSeatRequests([peer(["n1", "add", "", ""])])
        XCTAssertEqual(m.show.seats.count, n + 1, "the same request is taken once")
        m.followSeatRequests([peer(["n2", "ren", a, "Front"])])
        XCTAssertEqual(m.show.seats[0].name, "Front")
        m.followSeatRequests([peer(["n3", "del", "Front", ""])])
        XCTAssertEqual(m.show.seats.count, n)
    }

    // E-14 A screen is duplicated in its seat or to another seat; the copy has new ids and the original stays.
    func testDuplicateScreen() {
        let m = model()
        m.isMaster = true
        let o = m.show.outputs[0]
        let n = m.show.outputs.count
        m.duplicateOutput(o.id)
        XCTAssertEqual(m.show.outputs.count, n + 1)
        XCTAssertEqual(m.show.outputs[0].id, o.id)
        XCTAssertNotEqual(m.show.outputs[1].id, o.id)
        XCTAssertEqual(m.show.outputs[1].layers.count, o.layers.count)
        XCTAssertTrue(Set(m.show.outputs[1].layers.map(\.id)).isDisjoint(with: Set(o.layers.map(\.id))))
        XCTAssertNotEqual(m.show.outputs[1].name, o.name)
        let b = m.show.seats[1]
        let bn = b.outputs.count
        m.duplicateOutput(o.id, toSeat: b.id)
        XCTAssertEqual(m.show.seats[1].outputs.count, bn + 1)
        XCTAssertEqual(m.show.outputs[0].id, o.id, "the original stays")
    }

    // E-15 A follower's Screen menu (duplicate, copy, move, rename, delete) is asked of the master.
    func testScreenMenuAsksTheMasterFromAFollower() {
        let m = model()
        m.isMaster = true
        let id = m.show.outputs[0].id
        let n = m.show.outputs.count
        func peer(_ r: [String]) -> Master.Peer { Master.Peer(name: "pro", ver: "1", err: nil, warn: nil, file: nil, seatReq: r, at: 0) }
        m.followSeatRequests([peer(["a1", "odup", id, ""])])
        XCTAssertEqual(m.show.outputs.count, n + 1)
        m.followSeatRequests([peer(["a2", "orn", id, "Left"])])
        XCTAssertEqual(m.show.outputs[0].name, "Left")
        m.followSeatRequests([peer(["a3", "odel", m.show.outputs[1].id, ""])])
        XCTAssertEqual(m.show.outputs.count, n)
    }

    // E-5 The master tells the seat's PC which screen it edits (beacon `se`); the PC selects it once per choice.
    func testMasterEditingSelectionReachesTheSeatsPC() {
        let m = model()
        m.isMaster = true
        XCTAssertNil(m.editingBeacon, "own seat: nothing to say")
        m.viewSeat("sB")
        XCTAssertEqual(m.editingBeacon, ["B", "o3", "l4"], "the screen and the layer it has selected")
        m.viewSeat(nil)
        XCTAssertNil(m.editingBeacon)

        let f = model()
        f.isMaster = false
        var s = Fixtures.richShow()
        s.seatID = "sB"
        var o4 = OutputConfig(name: "Screen 2"); o4.id = "o4"
        s.seats[1].outputs.append(o4)
        f.show = s
        f.selectedOutput = "o3"
        f.applyEditing(["A", "o1"])
        XCTAssertEqual(f.selectedOutput, "o3", "another seat's screen is not selected here")
        f.applyEditing(["B", "o4"])
        XCTAssertEqual(f.selectedOutput, "o4")
        // the layer follows too (a layer of that screen), once per new choice
        var l5 = Layer(clipID: "c1"); l5.id = "l5"
        f.show.seats[1].outputs[1].layers.append(l5)
        f.applyEditing(["B", "o4", "l5"])
        XCTAssertEqual(f.selectedLayer, "l5")
        f.selectedLayer = nil
        f.applyEditing(["B", "o4", "l5"])
        XCTAssertNil(f.selectedLayer, "a layer picked by hand stays until the master picks another")
        f.applyEditing(["B", "o4", "nope"])
        XCTAssertNil(f.selectedLayer, "a layer this Mac does not have is ignored")
        f.selectedOutput = "o3"
        f.applyEditing(["B", "o4", "nope"])
        XCTAssertEqual(f.selectedOutput, "o3", "a screen picked by hand stays until the master picks another")
    }
}

final class PresenceTests: XCTestCase {
    private func hello(_ name: String, seat: String? = nil, os: String = "win") -> Message {
        var m = Message(k: "h"); m.name = name; m.os = os; m.seat = seat; m.ver = "0.4"
        return m
    }

    // P-1 A machine heard saying it is here is listed; one that went quiet drops out after 6 s; this Mac's own message is ignored.
    func testPresenceTable() {
        var t = PresenceTable()
        t.hear(hello("NAKA-MOUSE", seat: "B"), ownName: "pro", now: 100)
        t.hear(hello("box-1", os: "linux"), ownName: "pro", now: 101)
        t.hear(hello("pro"), ownName: "pro", now: 101)
        XCTAssertEqual(t.devices(now: 102).map(\.name), ["NAKA-MOUSE", "box-1"])
        XCTAssertEqual(t.devices(now: 102).first?.seat, "B")
        XCTAssertEqual(t.devices(now: 106.5).map(\.name), ["box-1"], "NAKA-MOUSE was last heard at 100")
        XCTAssertEqual(t.devices(now: 120).count, 0)
    }

    // P-2 Only `h` counts, and a message without a name is dropped; the wire form round-trips.
    func testPresenceMessage() {
        var t = PresenceTable()
        var b = hello("x"); b.k = "b"
        t.hear(b, ownName: "pro", now: 1)
        t.hear(Message(k: "h"), ownName: "pro", now: 1)
        XCTAssertEqual(t.devices(now: 1).count, 0)
        let back = Message.decode(hello("box-1", seat: "E", os: "linux").encoded())
        XCTAssertEqual([back?.k, back?.name, back?.seat, back?.os], ["h", "box-1", "E", "linux"])
    }
}

final class PracticeShowTests: XCTestCase {
    func testPracticeShowUsesBundledRunwayMovies() throws {
        guard Practice.sourceDir() != nil else { throw XCTSkip("samples/ not found") }
        let s = try XCTUnwrap(Practice.makeShow())
        XCTAssertEqual(s.clips.count, 4)
        XCTAssertEqual(s.clips.map { ($0.path as NSString).lastPathComponent }, Practice.movieNames)
        XCTAssertEqual(s.outputs[0].layers.count, 4)
        XCTAssertNotNil(s.outputs[0].layers[3].mask)
        for c in s.clips { XCTAssertTrue(FileManager.default.fileExists(atPath: c.path)) }
    }

    /// Switching Screens leaves no Layer selected, and coming back keeps it that way (Akira 2026-12-07).
    func testChooseScreenLeavesNoLayerSelected() {
        let m = AppModel(opts: Options(["SyncPlayer"]))
        var s = Fixtures.richShow()
        var a = s.seats[0].outputs[0]
        a.layers = ["la1", "la2"].map { id in var l = Layer(clipID: "c1"); l.id = id; return l }
        var b = OutputConfig(name: "Screen B"); b.id = "ob"
        b.layers = ["lb1"].map { id in var l = Layer(clipID: "c1"); l.id = id; return l }
        s.seats[0].outputs = [a, b]
        m.show = s
        m.selectedOutput = a.id
        m.selectedLayer = "la1"
        m.chooseScreen("ob")
        XCTAssertNil(m.selectedLayer)
        m.chooseScreen(a.id)
        XCTAssertNil(m.selectedLayer, "coming back does not pick a layer either")
    }

    /// A Screen's hidden flag is saved with the show, and an older file without it reads as shown (Akira 2026-12-07).
    func testScreenHiddenFlagIsSavedAndOldFilesAreShown() throws {
        var o = OutputConfig(name: "Screen 1")
        XCTAssertFalse(o.hidden)
        o.hidden = true
        let data = try JSONEncoder().encode(o)
        XCTAssertTrue(try JSONDecoder().decode(OutputConfig.self, from: data).hidden)
        let old = #"{"id":"x","name":"Screen 1","screen":0,"fullscreen":false,"layers":[]}"#.data(using: .utf8)!
        XCTAssertFalse(try JSONDecoder().decode(OutputConfig.self, from: old).hidden)
    }

    /// Several Screens picked in the Screens list: batch hide / full screen act on exactly those (Akira 2026-12-07).
    func testPickedScreensAreActedOnTogether() {
        let m = AppModel(opts: Options(["SyncPlayer"]))
        var s = Fixtures.richShow()
        s.seats[0].outputs = ["oa", "ob", "oc"].map { id in var o = OutputConfig(name: id); o.id = id; return o }
        m.show = s
        m.selectedOutput = "oa"
        XCTAssertEqual(m.pickedOutputs, ["oa"], "no picks: just the selected Screen")
        m.outputPicks = ["oa", "oc"]
        XCTAssertEqual(m.pickedOutputs, ["oa", "oc"], "picked Screens, in list order")
        m.setOutputsHidden(m.pickedOutputs, true)
        XCTAssertEqual(m.show.outputs.map(\.hidden), [true, false, true])
        m.setOutputsFullscreen(["ob"], true)
        XCTAssertEqual(m.show.outputs.map(\.fullscreen), [false, true, false])
        m.selectedOutput = "ob"
        XCTAssertTrue(m.outputPicks.isEmpty, "choosing another Screen drops the picks")
    }

    /// ⌘A and the dragged box pick Screens (Akira 2026-12-07).
    func testScreensSelectAllAndBoxPick() {
        let m = AppModel(opts: Options(["SyncPlayer"]))
        var s = Fixtures.richShow()
        s.seats[0].outputs = ["oa", "ob", "oc"].map { id in var o = OutputConfig(name: id); o.id = id; return o }
        m.show = s
        m.selectedOutput = "ob"
        m.selectAllScreens()
        XCTAssertEqual(m.pickedOutputs, ["oa", "ob", "oc"])
        XCTAssertEqual(m.selectedOutput, "ob", "the focus stays where it was")
        m.pickScreens(["oc", "ob"])
        XCTAssertEqual(m.pickedOutputs, ["ob", "oc"], "box picks, in list order")
        m.pickScreens(["oa"])
        XCTAssertEqual(m.pickedOutputs, ["oa"])
    }
}

final class SampleFootageTests: XCTestCase {
    func testSamplesAreCopiedAndAddedToFootageOnly() {
        let names = Practice.sampleNames()
        guard !names.isEmpty else { return XCTFail("the repository's samples/ has runway movies") }
        XCTAssertTrue(names.contains("runway01_ball.mp4"))
        XCTAssertEqual(names, names.sorted())
        let m = AppModel(opts: Options(["SyncPlayer"]))
        m.show.clips = []
        let layersBefore = m.show.outputs.flatMap(\.layers).count
        m.addSampleClips()
        XCTAssertEqual(m.show.clips.count, names.count, "one Footage entry per sample")
        XCTAssertEqual(m.show.outputs.flatMap(\.layers).count, layersBefore, "Footage only, no Layer")
        m.addSampleClips()
        XCTAssertEqual(m.show.clips.count, names.count, "a second press adds nothing (the same file once)")
    }
}

/// #384 Arrow-key nudge: whole Screen pixels.
final class NudgeTests: XCTestCase {
    func testOnePixelAndTenPixels() {
        let s = DisplaySettings()
        let size = CGSize(width: 1920, height: 1080)
        let a = AppModel.nudged(s, dxPx: 1, dyPx: 0, size: size)
        XCTAssertEqual(a.posX - s.posX, 1.0 / 1920, accuracy: 1e-12)
        XCTAssertEqual(a.posY, s.posY, accuracy: 1e-12)
        let b = AppModel.nudged(s, dxPx: 0, dyPx: 10, size: size)
        XCTAssertEqual(b.posY - s.posY, 10.0 / 1080, accuracy: 1e-12)
        let back = AppModel.nudged(a, dxPx: -1, dyPx: 0, size: size)
        XCTAssertEqual(back.posX, s.posX, accuracy: 1e-12)
    }
    func testNoSizeChangesNothing() {
        let s = DisplaySettings()
        XCTAssertEqual(AppModel.nudged(s, dxPx: 5, dyPx: 5, size: .zero), s)
    }
}
