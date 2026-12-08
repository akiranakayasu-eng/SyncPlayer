import SwiftUI

/// The Slice editor of the picked layer as its own panel (the same editor as in Properties).
struct SlicePanel: View {
    @ObservedObject var model: AppModel
    var body: some View {
        if let i = model.selectedLayerIndex, let clip = model.show.clip(model.editOutputs[i.o].layers[i.l].clipID) {
            CutsSection(model: model, layerID: model.editOutputs[i.o].layers[i.l].id, clipID: clip.id, path: clip.path)
        } else {
            Text(L("レイヤーを選ぶと、ここで Slice を編集します", "Pick a layer to edit its Slices here"))
                .font(.caption).foregroundColor(.secondary)
        }
    }
}
