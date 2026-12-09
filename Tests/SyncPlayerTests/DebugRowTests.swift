import XCTest
import SwiftUI
import AppKit
@testable import SyncPlayer

/// The Debug buttons stay one row in a narrow area (Akira 2026-12-09: they stacked into three).
@MainActor
final class DebugRowTests: XCTestCase {
    func testTheButtonsStayOneRowInAColumn() {
        _ = NSApplication.shared
        let model = AppModel(opts: Options(["SyncPlayer", "--name", "debugrow"]))
        let host = NSHostingView(rootView: VStack { DebugTools(model: model, status: model.status) }.frame(width: 220))
        XCTAssertGreaterThan(host.fittingSize.height, 10)
        XCTAssertLessThan(host.fittingSize.height, 34)
    }
}
