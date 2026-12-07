import XCTest
import SwiftUI
@testable import SyncPlayer

/// The gap between folded section headers in the inspector (Akira 2026-12-07), measured on a render.
@MainActor
final class FoldGapTests: XCTestCase {
    func testClosedHeadersAreCloseTogether() throws {
        guard #available(macOS 13.0, *) else { throw XCTSkip("ImageRenderer") }
        struct Probe: View {
            @State var a = false
            @State var b = false
            var body: some View {
                VStack(alignment: .leading, spacing: FoldLayout.spacing) {
                    FoldLabel(title: "Crop", isOpen: $a)
                    ThinLine()
                    FoldLabel(title: "Mask", isOpen: $b)
                }
                .frame(width: 280)
                .padding(.vertical, 10)
            }
        }
        let r = ImageRenderer(content: Probe().environment(\.colorScheme, .dark))
        r.scale = 1
        guard let img = r.cgImage, let data = img.dataProvider?.data, let ptr = CFDataGetBytePtr(data) else { return XCTFail("no render") }
        let w = img.width, h = img.height, bpr = img.bytesPerRow, bpp = img.bitsPerPixel / 8
        // Rows with any ink at the middle column's neighbourhood (alpha > 0).
        var ink: [Bool] = []
        for y in 0..<h {
            var any = false
            for x in stride(from: w / 3, to: w - 20, by: 7) where ptr[y * bpr + x * bpp + (bpp - 1)] > 8 || ptr[y * bpr + x * bpp] > 8 { any = true; break }
            ink.append(any)
        }
        // Runs of ink: header band, line, header band. The gap between the two bands, line included.
        var runs: [(start: Int, end: Int)] = []
        var i = 0
        while i < h { if ink[i] { var j = i; while j + 1 < h && ink[j + 1] { j += 1 }; runs.append((i, j)); i = j + 1 } else { i += 1 } }
        print("FOLDGAP runs \(runs)")
        XCTAssertGreaterThanOrEqual(runs.count, 2)
        let top = runs.first!, bottom = runs.last!
        let gap = bottom.start - top.end - 1
        print("FOLDGAP closed gap \(gap) pt (header band to header band)")
        XCTAssertLessThanOrEqual(gap, 10)
        XCTAssertGreaterThanOrEqual(gap, 6)
        XCTAssertEqual(FoldLayout.closedGap, 9)
    }
}
