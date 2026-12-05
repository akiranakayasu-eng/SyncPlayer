import XCTest
@testable import SyncPlayer

/// S-: the show file (docs/check-items.md section S).
final class ShowTests: XCTestCase {
    func roundTrip(_ s: Show) throws -> Show {
        let d = try XCTUnwrap(ShowStore.encode(s))
        return try JSONDecoder().decode(Show.self, from: d)
    }

    // S-1 A saved show reads back the same (everything the file holds).
    func testRichShowRoundTrips() throws {
        let s = Fixtures.richShow()
        var back = try roundTrip(s)
        back.seatID = s.seatID   // the seat choice is per Mac, not in the file
        XCTAssertEqual(back.fileContent, s.fileContent)
        XCTAssertEqual(Fixtures.problems(s), [])
    }

    // S-1 Writing twice gives the same bytes (no churn in the file; sorted keys).
    func testEncodingIsStable() throws {
        let s = Fixtures.richShow()
        XCTAssertEqual(ShowStore.encode(s), ShowStore.encode(try roundTrip(s)))
    }

    // S-2 An old show (no seats, no version) opens as one seat A.
    func testOldShowWithoutSeats() throws {
        let s = try Fixtures.decode(#"{"clips":[{"id":"c1","path":"/a.mov"}],"outputs":[{"name":"出力 1","layers":[{"clipID":"c1"}]}]}"#)
        XCTAssertEqual(s.seats.count, 1)
        XCTAssertEqual(s.seats[0].name, "A")
        XCTAssertEqual(s.outputs.count, 1)
        XCTAssertEqual(s.outputs[0].name, "Screen 1", "old default names read as Screen")
        XCTAssertEqual(s.version, 1)
    }

    // S-2 A hand-edited name typed by the user stays as typed (only old files are renamed).
    func testTypedNameStays() throws {
        let s = try Fixtures.decode(#"{"clips":[],"seats":[{"name":"A","outputs":[{"name":"出力 1","blend":{}}]}]}"#)
        XCTAssertEqual(s.seats[0].outputs[0].name, "出力 1")
    }

    // S-3 A file with a missing clips key is not a show.
    func testClipsAreRequired() {
        XCTAssertThrowsError(try Fixtures.decode(#"{"outputs":[]}"#))
    }

    // S-4 Duplicate seat ids in a hand-edited file become distinct.
    func testDuplicateSeatIDsAreFixed() throws {
        let s = try Fixtures.decode(#"{"clips":[],"seats":[{"id":"x","name":"A"},{"id":"x","name":"B"}]}"#)
        XCTAssertEqual(Set(s.seats.map(\.id)).count, 2)
    }

    // S-4 Duplicate layer ids / Screen ids in one file become distinct (docs/map.md F-2, fixed 2026-12-04):
    // selection and drag go by id.
    func testDuplicateLayerIDsAreFixed() throws {
        let s = try Fixtures.decode(#"""
        {"clips":[{"id":"c1","path":"/a"}],"seats":[{"id":"s","name":"A","outputs":[
          {"id":"o","name":"Screen 1","layers":[{"id":"l","clipID":"c1"},{"id":"l","clipID":"c1"}]},
          {"id":"o","name":"Screen 2","layers":[]}]}]}
        """#)
        XCTAssertEqual(Fixtures.problems(s).filter { $0.hasPrefix("duplicate") }, [])
        XCTAssertEqual(s.seats[0].outputs[0].layers.count, 2, "both layers stay")
    }

    // S-4 Duplicate clip ids must not stop the app (Transport takes the first).
    func testDuplicateClipIDsDoNotCrash() throws {
        let s = try Fixtures.decode(#"{"clips":[{"id":"c1","path":"/a"},{"id":"c1","path":"/b"}],"seats":[{"name":"A"}]}"#)
        XCTAssertEqual(s.clips.count, 2)
    }

    // S-4c A repeated copy of a Footage record must leave its references usable.
    func testOpeningDuplicateFootageRecordKeepsClipAndReferences() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".syncshow")
        defer { try? FileManager.default.removeItem(at: url) }
        let json = #"""
        {"clips":[{"id":"c1","path":"/movie.mov"},{"id":"c1","path":"/movie.mov"},{"id":"c2","path":"/movie.mov"}],
         "loopClip":"c2","seats":[{"audioClip":"c2","outputs":[{"layers":[{"clipID":"c1"},{"clipID":"c2"}]}]}]}
        """#
        try Data(json.utf8).write(to: url)
        let show = try XCTUnwrap(ShowStore.read(url))
        XCTAssertEqual(show.clips.map(\.id), ["c1"])
        XCTAssertEqual(show.outputs[0].layers.map(\.clipID), ["c1", "c1"])
        XCTAssertEqual(show.seat.audioClip, "c1")
        XCTAssertEqual(show.loopClip, "c1")
    }

    // S-5 Folders: a clip or layer in a folder that is gone is not in a folder.
    func testDanglingFoldersAreCleared() throws {
        let s = try Fixtures.decode(#"""
        {"clips":[{"id":"c1","path":"/a","folder":"gone"}],
         "seats":[{"name":"A","outputs":[{"name":"S","layers":[{"clipID":"c1","folder":"gone"}]}]}]}
        """#)
        XCTAssertNil(s.clips[0].folder)
        XCTAssertNil(s.seats[0].outputs[0].layers[0].folder)
    }

    // S-5 The layers of one folder sit together in the stack, in their own order.
    func testRegroupKeepsFolderLayersTogether() {
        var o = OutputConfig(name: "S")
        o.layerFolders = [Folder(id: "f", name: "F")]
        func layer(_ id: String, _ f: String?) -> Layer { var l = Layer(clipID: "c"); l.id = id; l.folder = f; return l }
        o.layers = [layer("a", "f"), layer("b", nil), layer("c", "f"), layer("d", nil)]
        o.regroupLayers()
        let ids = o.layers.map(\.id)
        let pos = ids.enumerated().filter { $0.element == "a" || $0.element == "c" }.map(\.offset)
        XCTAssertEqual(pos[1] - pos[0], 1, "a and c of the folder are next to each other: \(ids)")
        XCTAssertLessThan(ids.firstIndex(of: "a")!, ids.firstIndex(of: "c")!, "own order kept")
        XCTAssertEqual(Set(ids), ["a", "b", "c", "d"])
    }

    // S-6 Loop: a fixed length shorter than the minimum is raised; a loop clip that is gone is dropped.
    func testLoopSettingsAreCleaned() throws {
        let s = try Fixtures.decode(#"{"clips":[{"id":"c1","path":"/a"}],"seats":[{"name":"A"}],"loopLength":0.1,"loopClip":"zzz"}"#)
        XCTAssertEqual(s.loopLength, Show.minLoop)
        XCTAssertNil(s.loopClip)
        let n = try Fixtures.decode(#"{"clips":[],"seats":[{"name":"A"}],"loopLength":-5}"#)
        XCTAssertEqual(n.loopLength, 0)
        XCTAssertTrue(n.loopTogether, "loop together is on by default")
    }

    // S-7 Seat names and ids for new things are unused ones.
    func testNewSeatNameAndIDs() {
        var s = Show()
        XCTAssertEqual(s.newSeatName(), "B")
        s.seats = ["A", "B", "D"].map { Seat(name: $0) }
        XCTAssertEqual(s.newSeatName(), "C")
        s.seats = (65...90).map { Seat(name: String(UnicodeScalar(UInt8($0)))) }
        XCTAssertEqual(s.newSeatName(), "27")
        s.clips = [Clip(id: "c1", path: "a"), Clip(id: "c3", path: "b")]
        XCTAssertEqual(s.newClipID(), "c4", "skips used ids")
    }

    // S-8 Show.make: one Screen, one layer per movie, a grid for more than one.
    func testMakeShow() {
        let one = Show.make(paths: ["/a.mov"])
        XCTAssertEqual(one.outputs.count, 1)
        XCTAssertEqual(one.outputs[0].layers.count, 1)
        XCTAssertNil(one.outputs[0].layers[0].look.corners)
        let four = Show.make(paths: ["/a", "/b", "/c", "/d"])
        XCTAssertEqual(four.outputs[0].layers.count, 4)
        XCTAssertEqual(Fixtures.problems(four), [])
        for l in four.outputs[0].layers { XCTAssertEqual(l.look.corners?.count, 8) }
    }

    // S-8 Grid cells fill the Screen without overlapping, for any count.
    func testGridCornersTile() {
        for n in 1...20 {
            let cells = Show.gridCorners(count: n)
            XCTAssertEqual(cells.count, n)
            var rects: [(Double, Double, Double, Double)] = []
            for c in cells {
                XCTAssertEqual(c.count, 8)
                XCTAssertTrue(c.allSatisfy { $0 >= -1e-9 && $0 <= 1 + 1e-9 }, "n=\(n) in range")
                rects.append((c[0], c[1], c[2], c[5]))   // x0, yB, x1, yT
            }
            for i in rects.indices { for j in rects.indices where j > i {
                let a = rects[i], b = rects[j]
                let overlapX = min(a.2, b.2) - max(a.0, b.0), overlapY = min(a.3, b.3) - max(a.1, b.1)
                XCTAssertFalse(overlapX > 1e-9 && overlapY > 1e-9, "n=\(n) cells \(i),\(j) overlap")
            } }
        }
    }

    // S-9 fileLabel: same for any clip order, and short enough for one packet.
    func testFileLabel() {
        var s = Show()
        s.clips = ["b.mov", "a.mov"].enumerated().map { Clip(id: "c\($0.offset)", path: "/x/\($0.element)") }
        var t = s; t.clips.reverse()
        XCTAssertEqual(s.fileLabel, t.fileLabel)
        s.clips = (0..<300).map { Clip(id: "c\($0)", path: "/x/movie-number-\($0).mov") }
        XCTAssertLessThan(s.fileLabel.utf8.count, 400)
        XCTAssertTrue(s.fileLabel.contains("300"))
    }

    // S-10 Seat volume is clamped when read.
    func testSeatVolumeClamp() throws {
        let s = try Fixtures.decode(#"{"clips":[],"seats":[{"name":"A","audioVolume":7}]}"#)
        XCTAssertEqual(s.seats[0].audioVolume, 1)
    }

    // S-11 Edge blend: missing values read as default; gamma is kept in 0.5...4; old per-layer blend moves to the Screen.
    func testEdgeBlendReading() throws {
        let s = try Fixtures.decode(#"{"clips":[],"seats":[{"name":"A","outputs":[{"name":"S","blend":{"l":0.2,"gamma":99}}]}]}"#)
        let b = s.seats[0].outputs[0].blend
        XCTAssertEqual(b.l, 0.2); XCTAssertEqual(b.r, 0); XCTAssertEqual(b.gamma, 4)
        let old = try Fixtures.decode(#"{"clips":[{"id":"c","path":"/a"}],"seats":[{"name":"A","outputs":[{"name":"S","layers":[{"clipID":"c","look":{"blendL":0.3,"blendR":0.1}}]}]}]}"#)
        XCTAssertEqual(old.seats[0].outputs[0].blend.l, 0.3)
        XCTAssertEqual(old.seats[0].outputs[0].blend.r, 0.1)
    }

    // S-12 Corner and mesh values from a hand-edited file are kept in the range the controls allow.
    func testLookIsSanitised() throws {
        let l = try JSONDecoder().decode(DisplaySettings.self, from: Data(#"{"corners":[0,0,1],"meshCols":20,"meshRows":1,"mesh":[1,2,3],"feather":9}"#.utf8))
        XCTAssertNil(l.corners)
        XCTAssertEqual(l.meshCols, 4); XCTAssertEqual(l.meshRows, 4)
        XCTAssertTrue(l.mesh.isEmpty)
        XCTAssertEqual(l.feather, 0.5)
        XCTAssertEqual(l.meshOffsets.count, l.meshPointCount * 2)
    }

    // S-13 oldTransforms counts layers that look different since 0.3.5 (file version below 3).
    func testOldTransformsCount() throws {
        let s = try Fixtures.decode(#"{"version":2,"clips":[{"id":"c","path":"/a"}],"seats":[{"name":"A","outputs":[{"name":"S","layers":[{"clipID":"c","look":{"scale":2}},{"clipID":"c"}]}]}]}"#)
        XCTAssertEqual(s.oldTransforms, 1)
        XCTAssertEqual(Fixtures.richShow().oldTransforms, 0)
    }

    // S-14 The file keeps this Mac's seat out of it: two Macs on different seats save the same bytes.
    func testSeatChoiceIsNotInTheFile() throws {
        var a = Fixtures.richShow(), b = Fixtures.richShow()
        a.seatID = "sA"; b.seatID = "sB"
        // outputs/audio of "this seat" are also written for older versions, so only compare the seats part.
        let ea = try XCTUnwrap(try JSONSerialization.jsonObject(with: ShowStore.encode(a)!) as? [String: Any])
        let eb = try XCTUnwrap(try JSONSerialization.jsonObject(with: ShowStore.encode(b)!) as? [String: Any])
        XCTAssertEqual(ea["seats"] as? NSArray, eb["seats"] as? NSArray)
        XCTAssertNil(ea["seatID"])
    }

    // S-15 Reading and writing files on disk.
    func testReadWriteOnDisk() throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("sp-test-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let movie = dir.appendingPathComponent("a.mov")
        try Data([0]).write(to: movie)
        var s = Fixtures.richShow()
        s.clips[0].path = "/does/not/exist/a.mov"     // found next to the show file instead
        let f = dir.appendingPathComponent("x.syncshow")
        XCTAssertTrue(ShowStore.write(s, to: f))
        let back = try XCTUnwrap(ShowStore.read(f))
        XCTAssertEqual(back.clips[0].path, movie.standardizedFileURL.path)
        XCTAssertEqual(back.clips.count, s.clips.count)
        XCTAssertNil(ShowStore.read(dir.appendingPathComponent("missing.syncshow")))
        try Data("not json".utf8).write(to: dir.appendingPathComponent("bad.syncshow"))
        XCTAssertNil(ShowStore.read(dir.appendingPathComponent("bad.syncshow")))
    }

    // S-15 A relative path is read from the show's folder and a missing file keeps its (absolute) place.
    func testRelativePathsResolve() throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("sp-test-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: dir.appendingPathComponent("movies"), withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        try Data([0]).write(to: dir.appendingPathComponent("movies/m.mov"))
        var s = Show.make(paths: ["movies/m.mov", "movies/gone.mov"])
        s.id = "x"
        let f = dir.appendingPathComponent("r.syncshow")
        XCTAssertTrue(ShowStore.write(s, to: f))
        let back = try XCTUnwrap(ShowStore.read(f))
        XCTAssertTrue(FileManager.default.fileExists(atPath: back.clips[0].path))
        XCTAssertTrue(back.clips[1].path.hasPrefix("/"), "kept as an absolute place")
    }

    // S-16 Collect: the files of a show, scoped to one seat.
    func testCollectScopeAndItems() {
        let s = Fixtures.richShow()
        let b = Collect.scoped(s, seat: "sB")
        XCTAssertEqual(b.seats.map(\.name), ["B"])
        XCTAssertEqual(b.clips.map(\.id), ["c3"])
        XCTAssertEqual(Collect.scoped(s, seat: nil), s)
        XCTAssertEqual(Collect.scoped(s, seat: "nope"), s)
        let items = Collect.items(s)
        XCTAssertEqual(items.filter { $0.kind == "movie" }.count, 3)
        XCTAssertEqual(items.first { $0.path == "/m/c.mov" }?.seats.sorted(), ["A", "B"])
        XCTAssertTrue(items.allSatisfy { $0.size == nil }, "paths that do not exist are reported as not found")
    }
}
