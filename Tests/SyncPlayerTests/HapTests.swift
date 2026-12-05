import XCTest
@testable import SyncPlayer

/// V-1 to V-4: HAP movies (docs/check-items.md). The movies in Fixtures/hap are 128x72, 10 frames,
/// 1 second, made with `ffmpeg -c:v hap -format hap|hap_alpha|hap_q -chunks 1|4`.
final class HapTests: XCTestCase {
    private func fixture(_ name: String) -> URL {
        URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("Fixtures/hap/\(name).mov")
    }

    private func unpack(_ m: HapMovie, _ i: Int) -> [UInt8]? {
        var out = [UInt8](repeating: 0, count: m.pictureBytes)
        let ok = out.withUnsafeMutableBufferPointer { m.decode(frame: i, into: $0.baseAddress!) }
        return ok ? out : nil
    }

    /// V-1 The container is read: kind, size, frame count, length, and the frame for a time.
    func testHapContainerIsRead() throws {
        for (name, kind, bytes) in [("t_hap", HapMovie.Kind.dxt1, 4608), ("t_hap_alpha", .dxt5, 9216), ("t_hap_q", .ycocg, 9216)] {
            XCTAssertTrue(HapMovie.isHap(url: fixture(name)), name)
            let m = try XCTUnwrap(HapMovie(url: fixture(name)), name)
            XCTAssertEqual(m.kind, kind, name)
            XCTAssertEqual(m.width, 128); XCTAssertEqual(m.height, 72)
            XCTAssertEqual(m.frameCount, 10); XCTAssertEqual(m.duration, 1.0, accuracy: 1e-6)
            XCTAssertEqual(m.pictureBytes, bytes, name)
            XCTAssertEqual(m.frameIndex(at: 0), 0)
            XCTAssertEqual(m.frameIndex(at: 0.55), 5)
            XCTAssertEqual(m.frameIndex(at: 0.099), 0)
            XCTAssertEqual(m.frameIndex(at: 5), 9, "past the end holds the last frame")
        }
    }

    /// V-2 Every frame unpacks to the full picture, and a movie packed in 4 chunks gives the same
    /// bytes as the same movie in one piece.
    func testHapFramesUnpackAndChunksAgree() throws {
        for kind in ["hap", "hap_alpha", "hap_q"] {
            let one = try XCTUnwrap(HapMovie(url: fixture("t_\(kind)")))
            let four = try XCTUnwrap(HapMovie(url: fixture("c_\(kind)")))
            for i in [0, 4, 9] {
                let a = try XCTUnwrap(unpack(one, i), "\(kind) frame \(i)")
                let b = try XCTUnwrap(unpack(four, i), "\(kind) frame \(i) (chunks)")
                XCTAssertEqual(a, b, "\(kind) frame \(i)")
                XCTAssertGreaterThan(Set(a).count, 8, "the picture is not flat")
            }
            XCTAssertNotEqual(unpack(one, 0), unpack(one, 9), "frames differ")
        }
    }

    /// V-3 Things that are not HAP are left alone, and a frame cut short is refused, not read past its end.
    func testNotHapAndDamagedFrames() throws {
        XCTAssertFalse(HapMovie.isHap(url: URL(fileURLWithPath: "/nonexistent.mov")))
        XCTAssertFalse(HapMovie.isHap(url: URL(fileURLWithPath: #filePath)))
        let m = try XCTUnwrap(HapMovie(url: fixture("t_hap")))
        XCTAssertNil(unpack(m, -1)); XCTAssertNil(unpack(m, 10))
        var frame = [UInt8](repeating: 0, count: 64)
        let cap = m.pictureBytes
        var out = [UInt8](repeating: 0, count: cap)
        let ok = frame.withUnsafeMutableBufferPointer { f in
            out.withUnsafeMutableBufferPointer { o in HapDecode.frame(f.baseAddress!, 64, kind: .dxt1, into: o.baseAddress!, capacity: cap) }
        }
        XCTAssertFalse(ok, "zeros are not a frame")
        frame[0] = 20; frame[3] = 0xBB   // Snappy, 20 bytes claimed, 60 left, but the data is zeros: damaged
        let ok2 = frame.withUnsafeMutableBufferPointer { f in
            out.withUnsafeMutableBufferPointer { o in HapDecode.frame(f.baseAddress!, 64, kind: .dxt1, into: o.baseAddress!, capacity: cap) }
        }
        XCTAssertFalse(ok2)
    }

    /// V-4 Snappy: a literal and an overlapping copy ("abc" then 6 bytes from 3 back); data that does not fit is refused.
    func testSnappy() {
        let src: [UInt8] = [9, 0x08, 0x61, 0x62, 0x63, 0x16, 3, 0]
        var dst = [UInt8](repeating: 0, count: 16)
        let n = src.withUnsafeBufferPointer { s in dst.withUnsafeMutableBufferPointer { d in
            HapDecode.snappy(s.baseAddress!, s.count, into: d.baseAddress!, capacity: 16) } }
        XCTAssertEqual(n, 9)
        XCTAssertEqual(String(bytes: dst[0..<9], encoding: .ascii), "abcabcabc")
        let tooSmall = src.withUnsafeBufferPointer { s in dst.withUnsafeMutableBufferPointer { d in
            HapDecode.snappy(s.baseAddress!, s.count, into: d.baseAddress!, capacity: 8) } }
        XCTAssertNil(tooSmall)
        let cut = src.withUnsafeBufferPointer { s in dst.withUnsafeMutableBufferPointer { d in
            HapDecode.snappy(s.baseAddress!, 6, into: d.baseAddress!, capacity: 16) } }
        XCTAssertNil(cut)
    }
}
