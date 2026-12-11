import XCTest
@testable import SyncPlayer

/// #393 Units: % <-> px <-> mm for a known Screen.
final class PreviewUnitTests: XCTestCase {
    let ext = ScreenExtent(widthPx: 1920, heightPx: 1080, widthMM: 600, heightMM: 340)

    func testPercentToPxAndMm() {
        XCTAssertEqual(ext.value(0.1, .percent, vertical: false) ?? -1, 10, accuracy: 1e-9)
        XCTAssertEqual(ext.value(0.1, .px, vertical: false) ?? -1, 192, accuracy: 1e-9)
        XCTAssertEqual(ext.value(0.25, .mm, vertical: false) ?? -1, 150, accuracy: 1e-9)
        XCTAssertEqual(ext.value(0.5, .px, vertical: true) ?? -1, 540, accuracy: 1e-9, "vertical uses the height")
        XCTAssertEqual(ext.value(0.5, .mm, vertical: true) ?? -1, 170, accuracy: 1e-9)
    }

    func testBackToAFraction() {
        XCTAssertEqual(ext.fraction(192, .px, vertical: false) ?? -1, 0.1, accuracy: 1e-12)
        XCTAssertEqual(ext.fraction(150, .mm, vertical: false) ?? -1, 0.25, accuracy: 1e-12)
        XCTAssertEqual(ext.fraction(25, .percent, vertical: true) ?? -1, 0.25, accuracy: 1e-12)
        // A round trip keeps the value.
        for u in PreviewUnit.allCases {
            let v = ext.value(0.37, u, vertical: false)!
            XCTAssertEqual(ext.fraction(v, u, vertical: false) ?? -1, 0.37, accuracy: 1e-12)
        }
    }

    func testMmNeedsARealSize() {
        let none = ScreenExtent(widthPx: 1920, heightPx: 1080)
        XCTAssertFalse(none.has(.mm))
        XCTAssertTrue(none.has(.px) && none.has(.percent))
        XCTAssertNil(none.value(0.5, .mm, vertical: false))
        XCTAssertNil(none.fraction(10, .mm, vertical: false))
        XCTAssertTrue(ext.has(.mm))
    }

    func testText() {
        XCTAssertEqual(ScreenExtent.text(10, .percent), "10")
        XCTAssertEqual(ScreenExtent.text(12.5, .percent), "12.5")
        XCTAssertEqual(ScreenExtent.text(192.4, .px), "192")
        XCTAssertEqual(ScreenExtent.text(150.04, .mm), "150")
        XCTAssertEqual(ScreenExtent.text(150.26, .mm), "150.3")
        XCTAssertEqual(ext.label(0.1, .px, vertical: false), "192 px")
        XCTAssertEqual(ext.label(0.1, .percent, vertical: false), "10 %")
    }
}
