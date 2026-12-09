import XCTest
@testable import SyncPlayer

/// docs/design/message-vectors.json: the UDP message codec (docs/protocol.md "Messages", docs/core/core-spec.md 4.1).
/// The same file is run by cross/proto/tests/message_vectors.rs.
final class MessageVectorTests: XCTestCase {
    /// JSON equality where 1 and 1.0 are the same number, but a boolean is not a number.
    private func same(_ a: Any, _ b: Any) -> Bool {
        if let x = a as? [String: Any], let y = b as? [String: Any] {
            return x.count == y.count && x.allSatisfy { k, p in y[k].map { same(p, $0) } ?? false }
        }
        if let x = a as? [Any], let y = b as? [Any] { return x.count == y.count && zip(x, y).allSatisfy { same($0, $1) } }
        if let x = a as? NSNumber, let y = b as? NSNumber {
            let xb = CFGetTypeID(x) == CFBooleanGetTypeID(), yb = CFGetTypeID(y) == CFBooleanGetTypeID()
            return xb == yb && x.doubleValue == y.doubleValue
        }
        if let x = a as? String, let y = b as? String { return x == y }
        return false
    }

    func testSharedVectors() throws {
        let file = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .appendingPathComponent("../../docs/design/message-vectors.json").standardized
        let v = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any])
        let cases = try XCTUnwrap(v["cases"] as? [[String: Any]])
        XCTAssertGreaterThanOrEqual(cases.count, 16)
        for c in cases {
            let name = try XCTUnwrap(c["name"] as? String)
            let text = try XCTUnwrap((c["input"] as? [String: Any])?["text"] as? String)
            let expect = try XCTUnwrap(c["expect"] as? [String: Any])
            let got = Message.decode(Data(text.utf8))
            if expect["ok"] as? Bool == true {
                let m = try XCTUnwrap(got, "\(name): should be readable")
                let back = try JSONSerialization.jsonObject(with: m.encoded())
                XCTAssertTrue(same(back, try XCTUnwrap(expect["json"])), "\(name): got \(back), want \(String(describing: expect["json"]))")
            } else {
                XCTAssertNil(got, "\(name): should be unreadable")
            }
        }
    }
}
