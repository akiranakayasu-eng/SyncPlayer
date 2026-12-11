import Foundation

/// ⌥-click on a Layers eye: only that layer is shown, and the visibility before is remembered (#394), as pure functions.
extension OutputConfig {
    /// Which layer was visible, by id.
    var visibilityMap: [String: Bool] {
        layers.reduce(into: [:]) { $0[$1.id] = $1.visible }
    }
    /// Only `id` is visible.
    mutating func showOnly(_ id: String) {
        for i in layers.indices { layers[i].visible = layers[i].id == id }
    }
    /// Back to a remembered visibility (layers added since stay as they are).
    mutating func restoreVisibility(_ before: [String: Bool]) {
        for i in layers.indices { if let v = before[layers[i].id] { layers[i].visible = v } }
    }
}
