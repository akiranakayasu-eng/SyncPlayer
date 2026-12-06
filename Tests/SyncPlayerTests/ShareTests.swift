import XCTest
@testable import SyncPlayer

/// H-: handing the show to other machines, and collecting files (docs/check-items.md section H).
final class ShareTests: XCTestCase {
    func tempDir() throws -> URL {
        let d = FileManager.default.temporaryDirectory.appendingPathComponent("sp-share-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        addTeardownBlock { try? FileManager.default.removeItem(at: d) }
        return d
    }

    // H-1 The shared show carries file names only (no home folder names leave the Mac) and keeps everything else.
    func testPayloadHasNoFolders() throws {
        var s = Fixtures.richShow()
        s.clips[0].path = "/Users/someone/Movies/a.mov"
        s.seats[0].outputs[0].layers[0].mask = "/Users/someone/masks/round.png"
        let p = try XCTUnwrap(ShowShare.payload(for: s))
        let text = String(decoding: p.data, as: UTF8.self)
        XCTAssertFalse(text.contains("someone"), "no folder names in what is served")
        let back = try JSONDecoder().decode(Show.self, from: p.data)
        XCTAssertEqual(back.clips[0].path, "a.mov")
        XCTAssertEqual(back.seats[0].outputs[0].layers[0].mask, "round.png")
        XCTAssertEqual(back.seats.map(\.name), ["A", "B"])
        XCTAssertEqual(back.id, s.id)
        XCTAssertEqual(p.ref.size, p.data.count)
        XCTAssertEqual(p.ref.id, s.id)
    }

    // H-2 The revision changes when the show changes, and not otherwise.
    func testRevision() throws {
        let s = Fixtures.richShow()
        let a = try XCTUnwrap(ShowShare.payload(for: s)), b = try XCTUnwrap(ShowShare.payload(for: s))
        XCTAssertEqual(a.ref.rev, b.ref.rev)
        XCTAssertEqual(a.ref.rev.count, 16)
        var t = s; t.seats[1].name = "Z"
        XCTAssertNotEqual(try XCTUnwrap(ShowShare.payload(for: t)).ref.rev, a.ref.rev)
    }

    // H-3 A show over 1 MB is not served; a show with no movies is (Akira 2026-12-06: Footage may be empty).
    func testPayloadLimits() {
        XCTAssertNotNil(ShowShare.payload(for: Show()))
        var big = Fixtures.richShow()
        big.clips = (0..<20_000).map { Clip(id: "c\($0)", path: "/x/a-very-long-movie-name-number-\($0).mov") }
        XCTAssertNil(ShowShare.payload(for: big))
    }

    // H-4 Collect Files: copies movies and masks, paths become relative, same names get -2, a missing file is reported.
    func testCollectRun() throws {
        let src = try tempDir(), out = try tempDir()
        let a = src.appendingPathComponent("a.mov"), mask = src.appendingPathComponent("m.png")
        try Data(repeating: 1, count: 10).write(to: a); try Data(repeating: 2, count: 5).write(to: mask)
        try FileManager.default.createDirectory(at: src.appendingPathComponent("sub"), withIntermediateDirectories: true)
        let a2 = src.appendingPathComponent("sub/A.mov")     // same name, other case and folder
        try Data(repeating: 3, count: 7).write(to: a2)
        var s = Show.make(paths: [a.path, a2.path, "/nowhere/gone.mov"])
        s.seats[0].outputs[0].layers[0].mask = mask.path
        let dest = out.appendingPathComponent("Exhibit")
        let r = try Collect.run(s, to: dest, zip: false)
        XCTAssertEqual(r.copied, 3)
        XCTAssertEqual(r.missing, ["/nowhere/gone.mov"])
        let fm = FileManager.default
        XCTAssertTrue(fm.fileExists(atPath: dest.appendingPathComponent("movies/a.mov").path))
        XCTAssertTrue(fm.fileExists(atPath: dest.appendingPathComponent("movies/A-2.mov").path), "a name clash gets -2 (case-insensitive disks)")
        XCTAssertTrue(fm.fileExists(atPath: dest.appendingPathComponent("masks/m.png").path))
        XCTAssertTrue(fm.fileExists(atPath: dest.appendingPathComponent("report.txt").path))
        let back = try XCTUnwrap(ShowStore.read(dest.appendingPathComponent("Exhibit.syncshow")))
        XCTAssertEqual(back.clips[0].path, dest.appendingPathComponent("movies/a.mov").standardizedFileURL.path)
        XCTAssertEqual(back.clips.count, 3)
        // an existing folder is not written into, and not deleted
        XCTAssertThrowsError(try Collect.run(s, to: dest, zip: false))
        XCTAssertTrue(fm.fileExists(atPath: dest.appendingPathComponent("movies/a.mov").path))
        // the source files are untouched
        XCTAssertTrue(fm.fileExists(atPath: a.path))
    }

    // H-5 The same movie used twice is copied once.
    func testCollectCopiesOnce() throws {
        let src = try tempDir(), out = try tempDir()
        let a = src.appendingPathComponent("a.mov"); try Data([1]).write(to: a)
        var s = Show.make(paths: [a.path])
        s.clips.append(Clip(id: "c2", path: a.path))
        let r = try Collect.run(s, to: out.appendingPathComponent("X"), zip: false)
        XCTAssertEqual(r.copied, 1)
    }
}

final class FootageHeaderCRLFTests: XCTestCase {
    /// Swift treats "\r\n" as ONE Character, so splitting on "\r" or "\n" never split a real HTTP head.
    func testHeaderFoundInCRLFHead() {
        let head = "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 1234\r\nAccept-Ranges: bytes"
        XCTAssertEqual(FootageServe.header(head, "Content-Length"), "1234")
        XCTAssertEqual(FootageServe.header("GET /footage/a HTTP/1.1\r\nRange: bytes=10-\r\n", "Range"), "bytes=10-")
        XCTAssertEqual(FootageServe.header("a: 1\nb: 2", "b"), "2")
    }
}
