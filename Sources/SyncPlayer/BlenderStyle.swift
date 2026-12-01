import SwiftUI
import AppKit

// The control window's look after Blender (Akira 2026-12-01; the colours are in UIColors, Lang.swift).
// Only the looks are here; where things are and how they work is unchanged.

/// A rounded button with a fill that lightens under the pointer. `selected`: orange (a switch that is on).
struct BlenderButtonStyle: ButtonStyle {
    var selected = false
    func makeBody(configuration: Configuration) -> some View {
        BlenderButtonBody(configuration: configuration, selected: selected)
    }
}

private struct BlenderButtonBody: View {
    let configuration: ButtonStyleConfiguration
    let selected: Bool
    @State private var hover = false
    @Environment(\.isEnabled) private var enabled
    var body: some View {
        let fill = selected ? Color(nsColor: UIColors.select) : Color(nsColor: UIColors.button)
        configuration.label
            .padding(.horizontal, 3).padding(.vertical, 2)
            .foregroundColor(selected ? Color(nsColor: UIColors.selectText) : Color.primary)
            .background(RoundedRectangle(cornerRadius: 5).fill(fill))
            .overlay(RoundedRectangle(cornerRadius: 5)
                .fill(Color.white.opacity(configuration.isPressed ? 0.18 : hover && enabled ? 0.09 : 0)))
            .contentShape(RoundedRectangle(cornerRadius: 5))
            .onHover { hover = $0 }
            .opacity(enabled ? 1 : 0.4)
    }
}

/// Tabs as one row of words: the chosen one in an orange rounded box, the others plain.
struct BlenderTabs<T: Hashable>: View {
    let items: [(T, String)]
    @Binding var selection: T
    /// The items' texts are SF Symbol names.
    var icons = false
    /// Spread over the whole width (the tabs); false: as wide as the words (a small choice).
    var spread = true
    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array(items.enumerated()), id: \.offset) { _, it in
                let on = selection == it.0
                Button { selection = it.0 } label: {
                    Group {
                        if icons { Image(systemName: it.1) } else { Text(it.1) }
                    }
                        .font(.system(size: 12, weight: on ? .semibold : .regular))
                        .lineLimit(1)
                        .foregroundColor(on ? Color(nsColor: UIColors.selectText) : Color.primary)
                        .padding(.horizontal, spread ? 0 : 10)
                        .frame(maxWidth: spread ? .infinity : nil, minHeight: 24)
                        .background(RoundedRectangle(cornerRadius: 5).fill(on ? Color(nsColor: UIColors.select) : Color.clear))
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
        .fixedSize(horizontal: !spread, vertical: false)
    }
}

extension View {
    /// A number you can click and type: in a rounded box.
    func numberBox() -> some View {
        self.padding(.horizontal, 4).padding(.vertical, 1)
            .background(RoundedRectangle(cornerRadius: 5).fill(Color(nsColor: UIColors.button)))
    }

    /// A section's title bar: a rounded band across the column.
    func headerBar() -> some View {
        self.padding(.horizontal, 6).padding(.vertical, 3)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: 5).fill(Color(nsColor: UIColors.header)))
    }

    /// A panel: a rounded surface (the gap between panels shows the window's darker background).
    func panelSurface() -> some View {
        self.background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: UIColors.base)))
    }
}
