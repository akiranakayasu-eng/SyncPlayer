import SwiftUI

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

/// The registry: kind (LayoutTree.swift) → View.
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
    case .slice: SlicePanel(model: context.model)
    case .preview: EmptyView()   // drawn by the area itself (LayoutViews.swift)
    }
}
