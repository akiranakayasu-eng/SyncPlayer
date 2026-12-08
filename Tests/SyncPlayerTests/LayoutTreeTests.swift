import XCTest
@testable import SyncPlayer

/// The layout tree (docs/design/layout-schema.md). The cases of docs/design/layout-vectors.json are also run by
/// cross/proto/tests/layout_vectors.rs, so Mac and Windows give the same trees.
final class LayoutTreeTests: XCTestCase {
    private func vectors() throws -> [String: Any] {
        let file = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .appendingPathComponent("../../docs/design/layout-vectors.json").standardized
        return try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any])
    }

    private func apply(_ op: [String: Any], to x: PanelLayout) throws -> PanelLayout? {
        func s(_ key: String) throws -> String { try XCTUnwrap(op[key] as? String) }
        func n(_ key: String) throws -> Double { try XCTUnwrap(op[key] as? NSNumber).doubleValue }
        switch try s("type") {
        case "split":
            return x.split(try s("area"), axis: try XCTUnwrap(LayoutAxis(rawValue: s("axis"))), ratio: try n("ratio"),
                           kind: try XCTUnwrap(PanelKind(rawValue: s("kind"))))
        case "join": return x.join(keep: try s("keep"), remove: try s("remove"))
        case "swap": return x.swap(try s("a"), try s("b"))
        case "moveTab": return x.moveTab(from: try s("from"), tab: Int(try n("tab")), to: try s("to"), index: Int(try n("index")))
        case "resize": return x.resize(try s("split"), ratio: try n("ratio"))
        case "setCollapsed": return x.setCollapsed(try s("area"), try XCTUnwrap(op["collapsed"] as? Bool))
        case "close": return x.close(try s("area"))
        default: XCTFail("unknown operation"); return nil
        }
    }

    func testSharedVectors() throws {
        let v = try vectors()
        XCTAssertEqual(PanelLayout.parse(try XCTUnwrap(v["default"])), .standard)
        let cases = try XCTUnwrap(v["cases"] as? [[String: Any]])
        XCTAssertGreaterThanOrEqual(cases.count, 20)
        for c in cases {
            let name = try XCTUnwrap(c["name"] as? String)
            if let text = c["text"] as? String {
                let got = PanelLayout.load(Data(text.utf8))
                if c["expect"] as? String == "default" {
                    XCTAssertEqual(got, .standard, name)
                } else {
                    XCTAssertEqual(got, try XCTUnwrap(PanelLayout.parse(XCTUnwrap(c["expect"])), name), name)
                }
            } else {
                let input = try XCTUnwrap(PanelLayout.parse(XCTUnwrap(c["input"])), name)
                let got = try apply(XCTUnwrap(c["op"] as? [String: Any]), to: input)
                if c["expect"] is NSNull {
                    XCTAssertNil(got, name)
                } else {
                    let want = try XCTUnwrap(PanelLayout.parse(XCTUnwrap(c["expect"])), name)
                    XCTAssertEqual(got, want, name)
                }
            }
        }
    }

    func testRoundTrip() throws {
        XCTAssertEqual(PanelLayout.load(PanelLayout.standard.json()), .standard)
        let x = try XCTUnwrap(PanelLayout.standard.setCollapsed("bab", true)?.moveTab(from: "bb", tab: 2, to: "a", index: 1))
        XCTAssertNotEqual(x, .standard)
        XCTAssertEqual(PanelLayout.load(x.json()), x)
    }

    func testRatiosThatAreNotNumbersAreRefused() {
        XCTAssertNil(PanelLayout.standard.resize("", ratio: .nan))
        XCTAssertNil(PanelLayout.standard.split("a", axis: .v, ratio: .infinity, kind: .slice))
    }

    func testSplitStopsAtTheDeepestTreeThatCanBeRead() throws {
        var x = PanelLayout(root: .area(LayoutArea(tabs: [.preview])))
        var path = ""
        for _ in 0..<PanelLayout.maxDepth {
            x = try XCTUnwrap(x.split(path, axis: .h, ratio: 0.5, kind: .debug))
            path += "a"
        }
        XCTAssertNil(x.split(path, axis: .h, ratio: 0.5, kind: .debug))
        XCTAssertEqual(PanelLayout.load(x.json()), x)
    }

    func testWorkspace() throws {
        let w = Workspace(id: "w1", name: "Edit", icon: "slider.horizontal.3", layout: .standard, locked: true)
        let data = try JSONSerialization.data(withJSONObject: w.jsonObject)
        XCTAssertEqual(Workspace.parse(try JSONSerialization.jsonObject(with: data)), w)
        var broken = w.jsonObject
        broken["layout"] = ["version": 9]
        XCTAssertEqual(Workspace.parse(broken)?.layout, .standard)
        broken["locked"] = nil
        XCTAssertNil(Workspace.parse(broken))
    }
}
