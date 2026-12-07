import SwiftUI

/// The panels of the control window that can be placed: one panel = one kind = one View (stage 0 of the
/// panel layout work: the code is split, the window looks and works as before).
enum PanelKind: String, CaseIterable, Identifiable {
    case properties, setup, guide
    var id: String { rawValue }
}

/// What a panel is given by the place that holds it: the model, and the state that has to outlive the panel
/// (a panel is thrown away when its tab is not shown).
struct PanelContext {
    let model: AppModel
    let propertiesFolds: Binding<PropertiesFolds>
}

/// The registry: kind → View. A new panel is added here and nowhere else.
@MainActor @ViewBuilder func panelView(_ kind: PanelKind, _ context: PanelContext) -> some View {
    switch kind {
    case .properties: PropertiesPanel(model: context.model, folds: context.propertiesFolds)
    case .setup: SetupPanel(model: context.model)
    case .guide: GuidePanel(model: context.model)
    }
}
