import Foundation
import SwiftUI

/// The order of a Screen's layers and their folders, as pure functions of the data (docs/map.md R-5).
/// They used to live inside AppModel's menu / drag handlers, where only a window could run them; the
/// behaviour is the same, and Tests/SyncPlayerTests/LayerOrderTests.swift pins it (the front layer is
/// the LAST in `layers`; the list shows them reversed).
enum LayerStep {
    /// The layer moved (or there was nowhere to go).
    case moved
    /// The layer is at the edge of its folder: it does not step out by the arrows.
    case atFolderEdge
}

extension OutputConfig {
    /// ↑ ↓ on a layer: `d` = +1 toward the front, -1 toward the back. A folder's layers stay together:
    /// a layer at the edge of its own folder stays; one next to another folder's block jumps over the block.
    @discardableResult
    mutating func stepLayer(at index: Int, by d: Int) -> LayerStep {
        guard layers.indices.contains(index) else { return .moved }
        let me = layers[index]
        var j = index + d
        guard layers.indices.contains(j) else { return .moved }
        if let mine = me.folder, layers[j].folder != mine { return .atFolderEdge }
        if let other = layers[j].folder, other != me.folder {
            while layers.indices.contains(j + d), layers[j + d].folder == other { j += d }
        }
        layers.remove(at: index)
        layers.insert(me, at: j)
        return .moved
    }

    /// Puts layers into a folder (nil = out of any folder); the folder must exist. Folders stay together.
    mutating func setFolder(_ ids: Set<String>, to f: String?) {
        guard f == nil || layerFolders.contains(where: { $0.id == f }) else { return }
        for i in layers.indices where ids.contains(layers[i].id) { layers[i].folder = f }
        regroupLayers()
    }

    /// Drop of a dragged Layers row: it goes above (below = false) or below the row it was dropped on,
    /// in the shown order (front first). Dropped among a folder's layers it joins that folder; dropped
    /// elsewhere it is out of folders.
    mutating func dropLayer(_ id: String, onto target: String, below: Bool) {
        var shown = Array(layers.reversed())
        guard let s = shown.firstIndex(where: { $0.id == id }), let t = shown.firstIndex(where: { $0.id == target }) else { return }
        shown.move(fromOffsets: IndexSet(integer: s), toOffset: below ? t + 1 : t)
        layers = Array(shown.reversed())
        setFolder([id], to: layers.first { $0.id == target }?.folder)
    }

    /// A dragged folder: all its layers move together to above (or below) the row dropped on. Dropped
    /// on a layer of another folder it goes above / below that whole folder (never inside it).
    mutating func dropFolder(_ fid: String, onto target: String, below: Bool) {
        let shown = Array(layers.reversed())
        guard let t = shown.first(where: { $0.id == target }) else { return }
        if t.folder == fid { return }
        let block = shown.filter { $0.folder == fid }
        guard !block.isEmpty else { return }
        var rest = shown.filter { $0.folder != fid }
        var at: Int
        if let tf = t.folder {
            let idx = rest.indices.filter { rest[$0].folder == tf }
            at = below ? (idx.last ?? 0) + 1 : (idx.first ?? 0)
        } else {
            let i = rest.firstIndex { $0.id == target } ?? 0
            at = below ? i + 1 : i
        }
        at = min(max(at, 0), rest.count)
        rest.insert(contentsOf: block, at: at)
        layers = Array(rest.reversed())
    }

    /// ⌘] / ⌘[ : each of `ids` one step toward the front (d = +1) or the back (d = -1), the picked layers keeping
    /// their order. A layer at an edge stays, and the picked block stays together at the edge.
    mutating func stepLayers(_ ids: Set<String>, by d: Int) {
        let order = layers.map(\.id).filter { ids.contains($0) }
        for id in (d > 0 ? order.reversed() : order) {
            guard let i = layers.firstIndex(where: { $0.id == id }) else { continue }
            let j = i + d
            if layers.indices.contains(j), ids.contains(layers[j].id) { continue }   // blocked by another picked layer
            stepLayer(at: i, by: d)
        }
    }

    /// ⇧⌘] / ⇧⌘[ : `ids` to the very front (toFront) or the very back, out of any folder, keeping their order.
    mutating func sendLayers(_ ids: Set<String>, toFront: Bool) {
        let moving = layers.filter { ids.contains($0.id) }
        guard !moving.isEmpty else { return }
        let rest = layers.filter { !ids.contains($0.id) }
        layers = toFront ? rest + moving : moving + rest
        setFolder(ids, to: nil)
    }
}
