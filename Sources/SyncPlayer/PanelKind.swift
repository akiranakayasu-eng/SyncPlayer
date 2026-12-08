import SwiftUI

/// The panels of the control window that can be placed: one panel = one kind = one View (stage 0 of the
/// panel layout work: the code is split, the window looks and works as before).
enum PanelKind: String, CaseIterable, Identifiable {
    case layers, footage, properties, setup, guide, screens, seatMap, audio, debug
    var id: String { rawValue }
}

/// The state that has to outlive a panel (a panel is thrown away when its tab is not shown): the place that
/// holds the panels keeps it.
struct PanelState: Equatable {
    var sidebar = SidebarUI()
    var folds = PropertiesFolds()
}

/// What a panel is given by the place that holds it.
struct PanelContext {
    let model: AppModel
    let state: Binding<PanelState>
}

/// The registry: kind → View. A new panel is added here and nowhere else.
@MainActor @ViewBuilder func panelView(_ kind: PanelKind, _ context: PanelContext) -> some View {
    switch kind {
    case .layers: LayersPanel(model: context.model, ui: context.state.sidebar)
    case .footage: FootagePanel(model: context.model, ui: context.state.sidebar)
    case .properties: PropertiesPanel(model: context.model, folds: context.state.folds)
    case .setup: SetupPanel(model: context.model)
    case .guide: GuidePanel(model: context.model)
    case .screens: ScreensPanel(model: context.model)
    case .seatMap: SeatMapView(model: context.model, embedded: true)
    case .audio: AudioPanel(model: context.model)
    case .debug: DebugPanel(model: context.model)
    }
}
