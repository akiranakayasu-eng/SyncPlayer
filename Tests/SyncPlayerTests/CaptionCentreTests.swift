import XCTest
import SwiftUI
@testable import SyncPlayer

/// The caption over the time fields is centred on them (Akira 2026-12-07), measured on a render.
@MainActor
final class CaptionCentreTests: XCTestCase {
    private func inkCentre(_ img: CGImage, where match: (UInt8, UInt8, UInt8) -> Bool) -> (x: Double, count: Int)? {
        guard let data = img.dataProvider?.data, let p = CFDataGetBytePtr(data) else { return nil }
        let bpp = img.bitsPerPixel / 8, bpr = img.bytesPerRow
        var lo = Int.max, hi = Int.min, n = 0
        for y in 0..<img.height { for x in 0..<img.width {
            let o = y * bpr + x * bpp
            if match(p[o], p[o + 1], p[o + 2]) { lo = min(lo, x); hi = max(hi, x); n += 1 }
        } }
        return n > 0 ? (Double(lo + hi + 1) / 2, n) : nil
    }

    func testCaptionIsCentredOverTheFieldsEvenWhenWider() throws {
        guard #available(macOS 13.0, *) else { throw XCTSkip("ImageRenderer") }
        for captionText in ["位置 / ループ", "位置 / ループ = かなり長い映像の名前.mp4"] {
            struct Probe: View {
                let text: String
                var body: some View {
                    HStack(spacing: 0) {
                        CaptionedGroup(caption: Text(text).font(.system(size: 9, weight: .bold)).foregroundColor(Color(red: 1, green: 0, blue: 0))) {
                            HStack(spacing: 0) {
                                Color(red: 0, green: 0, blue: 1).frame(width: 56, height: 14)
                                Color(red: 0, green: 0, blue: 1).frame(width: 14, height: 14)
                                Color(red: 0, green: 0, blue: 1).frame(width: 50, height: 14)
                            }
                        }
                    }
                    .padding(.horizontal, 120).padding(.vertical, 6)
                    .background(Color.white)
                }
            }
            let r = ImageRenderer(content: Probe(text: captionText).environment(\.colorScheme, .light))
            r.scale = 1
            let img = try XCTUnwrap(r.cgImage)
            // RGBA or BGRA: tell red from blue by which of the first/third channel is large.
            let bgra = img.bitmapInfo.contains(.byteOrder32Little)
            let isRed: (UInt8, UInt8, UInt8) -> Bool = { a, b, c in let (rr, bb) = bgra ? (c, a) : (a, c); return rr > 200 && bb < 80 && b < 80 }
            let isBlue: (UInt8, UInt8, UInt8) -> Bool = { a, b, c in let (rr, bb) = bgra ? (c, a) : (a, c); return bb > 200 && rr < 80 && b < 80 }
            let red = try XCTUnwrap(inkCentre(img, where: isRed)), blue = try XCTUnwrap(inkCentre(img, where: isBlue))
            print("CAPTION centre red \(red.x) blue \(blue.x) (\(captionText))")
            XCTAssertEqual(red.x, blue.x, accuracy: 1.5, "caption centre vs fields centre: \(captionText)")
        }
    }
}
