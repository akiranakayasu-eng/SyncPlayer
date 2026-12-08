import SwiftUI

/// What the two panels of the left column have to keep while they are not shown (switching Layers /
/// Footage throws the panel away): the column holds it.
struct SidebarUI: Equatable {
    var renamingLayer: String?
    /// The layer whose "Replace Clip" popover is open, and the clip under the pointer in it (small silent preview).
    var replaceFor: String?
    var replaceHover: String?
    var folderRenaming: String?
    var folderText = ""
    /// The Layers row a layer is being dragged over (drawn with a blue line).
    var layerDropTarget: String?
    var layerDropBelow = false
    var layerRowH: CGFloat = 24
    var renameText = ""
    /// Where the rows' Duration column ends (global x), measured from the rows, so the header's Duration lines up
    /// with the values whatever insets the List puts around its rows (Akira 2026-12-07).
    var layersEdge: CGFloat?
    var clipsEdge: CGFloat?
    /// Preview sound for the selected footage: off by default (the operator Mac drives the show speakers).
    var clipPreviewSound = false
}

/// How tall the lists of the left column are.
protocol SidebarListSizing {}

extension SidebarListSizing {
    /// The height dragged for a list, or (0) just tall enough for its rows.
    func listH(_ dragged: Double, _ rows: Int, max m: Int, row: CGFloat = 28) -> CGFloat {
        dragged > 0 ? CGFloat(dragged) : listHeight(rows, max: m, row: row)
    }

    /// A list just tall enough for its rows (up to max rows; more scroll inside the list).
    func listHeight(_ rows: Int, max m: Int, row: CGFloat = 28) -> CGFloat { ListLayout.height(rows: rows, max: m, row: row) }

    func emptyRowHeight(listHeight h: CGFloat, rows: Int, row: CGFloat = 28) -> CGFloat { ListLayout.emptyRow(listHeight: h, rows: rows, row: row) }
}
