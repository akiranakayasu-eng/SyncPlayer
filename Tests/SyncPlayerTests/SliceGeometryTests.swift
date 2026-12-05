import CoreGraphics
import XCTest
@testable import SyncPlayer

final class SliceGeometryTests: XCTestCase {
    private let bounds = CGRect(x: 20, y: 30, width: 100, height: 80)

    // C-15 The renderer samples the stored fractions of the source movie.
    func testRectangleOnly() {
        var cut = Cut(id: "rect", name: "Slice", x: 0.1, y: 0.2, w: 0.5, h: 0.6)
        cut.invert = true
        XCTAssertEqual(SliceGeometry.sourceRect(cut), CGRect(x: 0.1, y: 0.2, width: 0.5, height: 0.6))
        let mask = SliceGeometry.mask(cut, in: bounds)
        XCTAssertTrue(mask.paths.isEmpty)
        XCTAssertFalse(mask.isInverted)
        check(cut, samples: [(0.5, 0.5, true), (1.1, 0.5, false)])
    }

    func testTriangleUsesTopLeftSliceCoordinates() {
        var cut = Fixtures.rect()
        cut.shape = triangle
        check(cut, samples: [(0.2, 0.2, true), (0.8, 0.8, false)])
    }

    func testBezierCircleIncludesAreaBeyondItsAnchorPolygon() {
        var cut = Fixtures.rect()
        let center = 0.5
        let radius = 0.4
        let tangent = radius * 0.5522847498307936
        cut.shape = (0..<4).map { index in
            let angle = Double(index) * .pi / 2
            var point = CutPoint(center + radius * cos(angle), center + radius * sin(angle))
            point.ox = point.x - tangent * sin(angle)
            point.oy = point.y + tangent * cos(angle)
            point.ix = point.x + tangent * sin(angle)
            point.iy = point.y - tangent * cos(angle)
            return point
        }
        check(cut, samples: [(0.5, 0.5, true), (0.75, 0.75, true), (0.85, 0.85, false)])
    }

    func testTwoClosedPathsUseUnionEvenWithOppositeWinding() {
        var cut = Fixtures.rect()
        cut.shape = triangle
        cut.more = [CutPath(points: triangle.reversed().map { CutPoint(1 - $0.x, 1 - $0.y) })]
        XCTAssertEqual(SliceGeometry.mask(cut, in: bounds).paths.count, 2)
        check(cut, samples: [(0.2, 0.2, true), (0.8, 0.8, true), (0.5, 0.5, true), (0.98, 0.02, false)])
    }

    func testOpenPathsAreIgnored() {
        var cut = Fixtures.rect()
        cut.shape = triangle
        cut.shapeOpen = true
        cut.more = [CutPath(points: triangle.map { CutPoint(1 - $0.x, 1 - $0.y) })]
        XCTAssertEqual(SliceGeometry.mask(cut, in: bounds).paths.count, 1)
        check(cut, samples: [(0.2, 0.2, false), (0.8, 0.8, true)])
        cut.more = []
        check(cut, samples: [(0.2, 0.2, true), (0.8, 0.8, true)])
    }

    func testInvertComplementsTheUnionWithinMaskBounds() {
        var cut = Fixtures.rect()
        cut.shape = triangle
        cut.more = [CutPath(points: triangle.map { CutPoint(1 - $0.x, 1 - $0.y) })]
        cut.invert = true
        XCTAssertTrue(SliceGeometry.mask(cut, in: bounds).isInverted)
        check(cut, samples: [(0.2, 0.2, false), (0.8, 0.8, false), (0.5, 0.5, false), (0.98, 0.02, true), (1.1, 0.5, false)])
    }

    private var triangle: [CutPoint] {
        [CutPoint(0.05, 0.05), CutPoint(0.05, 0.98), CutPoint(0.98, 0.05)]
    }

    private func check(_ cut: Cut, samples: [(Double, Double, Bool)],
                       file: StaticString = #filePath, line: UInt = #line) {
        let mask = SliceGeometry.mask(cut, in: bounds)
        let macPaths = cut.closedPaths.map { GPU.outline($0, w: bounds.width, h: bounds.height) }
        for (x, y, expected) in samples {
            let local = CGPoint(x: x * bounds.width, y: (1 - y) * bounds.height)
            let point = CGPoint(x: bounds.minX + local.x, y: bounds.minY + local.y)
            let insideMacPath = macPaths.contains { $0.contains(local, using: .winding) }
            let macShowsPoint = bounds.contains(point) && (macPaths.isEmpty || insideMacPath != cut.invert)
            XCTAssertEqual(macShowsPoint, expected, "Mac at (\(x), \(y))", file: file, line: line)
            XCTAssertEqual(mask.contains(point), macShowsPoint, "Shared at (\(x), \(y))", file: file, line: line)
        }
    }
}
