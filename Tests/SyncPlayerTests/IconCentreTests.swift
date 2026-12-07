import XCTest
import SwiftUI
import AppKit
@testable import SyncPlayer

/// Draws every transport / icon button's symbol offscreen (white on black, in the button's own label frame) and
/// measures where its ink is against the frame's centre, in points (Akira 2026-12-07: "高さ中心を見ていない").
/// Prints one `CENTRE …` line per symbol and writes a PNG of each (set CENTRE_OUT to a folder to keep them).
/// With CENTRE_STRICT=1 (tools/check-icon-centre.sh) a symbol more than 0.5 pt off centre fails the test.
/// "box" = centre of the ink's bounding box; "mass" = its centre of mass. A play triangle is judged against the
/// middle of the two (its optical centre), the ±N-second arrows by the circle (mass) in y, everything else by the box.
@MainActor
final class IconCentreTests: XCTestCase {
    struct Ink { var bx: Double; var by: Double; var mx: Double; var my: Double }

    func measure<V: View>(_ glyph: V, width: Double, height: Double, scale: Double = 8) -> (Ink, CGImage)? {
        let v = ZStack { Color.black; glyph.foregroundColor(.white) }.frame(width: width, height: height)
        let r = ImageRenderer(content: v); r.scale = scale
        guard let img = r.cgImage else { return nil }
        let w = img.width, h = img.height
        var px = [UInt8](repeating: 0, count: w * h * 4)
        guard let ctx = CGContext(data: &px, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                                  space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        ctx.draw(img, in: CGRect(x: 0, y: 0, width: w, height: h))
        var minX = w, maxX = -1, minY = h, maxY = -1
        var sum = 0.0, sx = 0.0, sy = 0.0
        for y in 0..<h { for x in 0..<w {
            let g = Double(px[(y * w + x) * 4 + 1]) / 255
            if g > 0.3 { minX = min(minX, x); maxX = max(maxX, x); minY = min(minY, y); maxY = max(maxY, y) }
            sum += g; sx += g * (Double(x) + 0.5); sy += g * (Double(y) + 0.5)
        } }
        guard maxX >= 0, sum > 0 else { return nil }
        let k = Double(img.width) / width     // pixels per point
        let cx = width / 2, cy = height / 2    // the frame's centre (CGContext rows run top to bottom here)
        let ink = Ink(bx: (Double(minX + maxX + 1) / 2) / k - cx, by: (Double(minY + maxY + 1) / 2) / k - cy,
                      mx: sx / sum / k - cx, my: sy / sum / k - cy)
        return (ink, img)
    }

    private func png(_ img: CGImage, _ name: String) {
        guard let dir = ProcessInfo.processInfo.environment["CENTRE_OUT"] else { return }
        try? FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
        let rep = NSBitmapImageRep(cgImage: img)
        if let d = rep.representation(using: .png, properties: [:]) { try? d.write(to: URL(fileURLWithPath: "\(dir)/\(name).png")) }
    }

    private var strict: Bool { ProcessInfo.processInfo.environment["CENTRE_STRICT"] == "1" }

    private func judge(_ label: String, _ icon: String, raw: Ink, now: Ink, img: CGImage) {
        func f(_ d: Double) -> String { String(format: "%+.2f", d) }
        let optical = icon == "play.fill"
        let ring = icon.hasPrefix("gobackward") || icon.hasPrefix("goforward")   // the circle's centre, not the arrowhead's box
        let tx = optical ? (now.bx + now.mx) / 2 : now.bx
        let ty = ring ? now.my : now.by
        print("CENTRE \(label) \(icon): raw box(\(f(raw.bx)),\(f(raw.by))) mass(\(f(raw.mx)),\(f(raw.my))) | now box(\(f(now.bx)),\(f(now.by))) mass(\(f(now.mx)),\(f(now.my))) → off(\(f(tx)),\(f(ty))) pt")
        png(img, "\(label)-\(icon)")
        if strict {
            XCTAssertLessThanOrEqual(abs(tx), 0.5, "\(label) \(icon) is \(f(tx)) pt off in x")
            XCTAssertLessThanOrEqual(abs(ty), 0.5, "\(label) \(icon) is \(f(ty)) pt off in y")
        }
    }

    func testTransportButtonsAreCentred() throws {
        for big in [false, true] {
            for icon in ["backward.end.fill", "gobackward.5", "play.fill", "pause.fill", "goforward.5"] {
                let w = big ? 34.0 : 26.0
                guard let (raw, _) = measure(TransportButton.glyph(icon, big: big, nudge: false), width: w, height: 26),
                      let (now, img) = measure(TransportButton.glyph(icon, big: big), width: w, height: 26) else { XCTFail("no image for \(icon)"); continue }
                judge(big ? "transport20" : "transport15", icon, raw: raw, now: now, img: img)
            }
        }
    }

    func testIconButtonsAreCentred() throws {
        let icons = ["plus", "minus", "folder.badge.plus", "arrow.up", "arrow.down", "square.grid.2x2", "folder", "plus.circle",
                     "wand.and.rays", "minus.circle", "circle.lefthalf.filled", "crop", "rectangle.dashed", "square.dashed",
                     "backward.end.fill", "play.fill", "pause.fill", "trash", "arrow.left.arrow.right"]
        for icon in icons {
            guard let (raw, _) = measure(IconButton.glyph(icon, nudge: false), width: 18, height: 14),
                  let (now, img) = measure(IconButton.glyph(icon), width: 18, height: 14) else { XCTFail("no image for \(icon)"); continue }
            judge("icon13", icon, raw: raw, now: now, img: img)
        }
    }
}

/// The Duration column: the header's name and the rows' values end at the same x, and the space to the right of
/// them is only the list's own inset (Akira 2026-12-07: "durationの右は空きすぎ"). Measured on an offscreen drawing
/// of the real ColumnHeader and LengthText in a 200 pt wide strip.
@MainActor
final class DurationColumnTests: XCTestCase {
    func testHeaderAndValuesEndTogetherNearTheRightEdge() throws {
        let strip = VStack(spacing: 24) {
            ColumnHeader(numberWidth: nil, gapForEye: false, spacing: 4, sort: .constant(nil), nameKey: .fileName, help: "")
            HStack(spacing: 0) { Spacer(minLength: 0); LengthText(seconds: 4, loop: false) }.padding(.horizontal, 10)
        }
        .environment(\.colorScheme, .dark).frame(width: 200, height: 70, alignment: .top)
        let r = ImageRenderer(content: ZStack { Color.black; strip }.frame(width: 200, height: 70)); r.scale = 8
        let img = try XCTUnwrap(r.cgImage)
        let w = img.width, h = img.height
        var px = [UInt8](repeating: 0, count: w * h * 4)
        let ctx = try XCTUnwrap(CGContext(data: &px, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                                          space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        ctx.draw(img, in: CGRect(x: 0, y: 0, width: w, height: h))
        func rightEdge(rows: Range<Int>) -> Double {
            var m = -1
            for y in rows { for x in 0..<w where Double(px[(y * w + x) * 4 + 1]) / 255 > 0.15 { m = max(m, x) } }
            return Double(m + 1) / 8
        }
        let head = rightEdge(rows: 0..<(h / 2 - 4)), value = rightEdge(rows: (h / 2)..<h)
        print("CENTRE duration header right edge \(head) pt, value right edge \(value) pt (strip 200 pt: margin \(200 - value) pt)")
        XCTAssertEqual(head, value, accuracy: 0.5, "header and values end at the same x")
        XCTAssertLessThanOrEqual(200 - value, 12, "the space to the right is the inset only")
    }
}
