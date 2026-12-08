import SwiftUI

/// Under the preview: Screens, Seat Map, Audio and Debug as tabs in one place.
struct BottomArea: View {
    @ObservedObject var model: AppModel
    let status: StatusModel
    /// The panel under the preview: 2 = Screens, 1 = Seat Map, 3 = Audio, 0 = Debug (Status); kept per Mac.
    @AppStorage("ui.bottomTab") private var bottomTab = 2
    @State private var state = PanelState()

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            // Debug (the per-clip Status) and Seat Map as tabs in one place (Akira 2026-12-01).
            HStack(spacing: 6) {
                BlenderTabs(items: [(2, "Screens"), (1, "Seat Map"), (3, "Audio"), (0, "Debug")], selection: $bottomTab, spread: false, reorderKey: "bottom")
                if bottomTab == 0 {
                DebugLegend()
                }
                Spacer(minLength: 4)
                if bottomTab == 0 {
                DebugTools(model: model, status: status)
                }
            }
            panelView(bottomTab == 0 ? .debug : bottomTab == 1 ? .seatMap : bottomTab == 3 ? .audio : .screens,
                      PanelContext(model: model, state: $state))
        }
    }
}
