import SwiftUI

/// Sync Settings (docs/design/sync-onoff-passphrase.md; Akira 2026-12-06): Sync / No-Sync is changed only here,
/// with a confirmation, and takes effect when the app is opened again. The main screen only shows the state.
struct SyncSettingsView: View {
    @Environment(\.dismiss) private var dismiss
    @State private var pick = FollowerModel.syncOn
    @State private var confirm = false
    @State private var done = false

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Sync Settings").font(.title2.bold())
            Text("Current state: \(FollowerModel.syncOn ? "Sync" : "No-Sync")").font(.headline)
            SyncSlideSwitch(on: $pick)
            Text("No-Sync: opens no network port, asks no Bonjour question, sends and hears nothing, and plays alone. Use this on shared networks such as a university (default).\nSync: for a closed exhibition network, on every device that takes part.")
                .font(.caption).foregroundColor(.secondary)
            if done { Text("Changed. Close the app and open it again to apply.").foregroundColor(.orange) }
            HStack {
                Button("Close") { dismiss() }
                Spacer()
                Button("Change…") { confirm = true }
                    .buttonStyle(.borderedProminent)
                    .disabled(pick == FollowerModel.syncOn)
            }
            Text("The passphrase will be added to this screen in the next version.").font(.caption2).foregroundColor(.secondary)
        }
        .padding(24)
        .alert(pick ? "Switch to Sync?" : "Switch to No-Sync?", isPresented: $confirm) {
            Button(pick ? "Switch to Sync" : "Switch to No-Sync", role: .destructive) {
                UserDefaults.standard.set(pick, forKey: "syncEnabled")
                done = true
            }
            Button("Cancel", role: .cancel) { pick = FollowerModel.syncOn }
        } message: {
            Text(pick ? "This device will connect to devices on the same network by itself and accept the master's commands, footage and settings. On shared networks, stay on No-Sync."
                      : "This device will drop its connection to other devices and play alone.")
        }
    }
}

/// A slide switch: No-Sync on the left, Sync on the right. Tap or drag the knob; the chosen side is a solid accent track.
struct SyncSlideSwitch: View {
    @Binding var on: Bool
    var body: some View {
        HStack(spacing: 12) {
            Text("No-Sync").fontWeight(on ? .regular : .bold).foregroundColor(on ? .secondary : .primary)
            ZStack(alignment: on ? .trailing : .leading) {
                Capsule().fill(on ? Color.accentColor : Color.gray.opacity(0.55)).frame(width: 68, height: 34)
                Circle().fill(Color.white).shadow(radius: 1).frame(width: 28, height: 28).padding(3)
            }
            .contentShape(Capsule())
            .animation(.easeInOut(duration: 0.15), value: on)
            .gesture(DragGesture(minimumDistance: 0).onEnded { v in
                on = abs(v.translation.width) > 8 ? v.translation.width > 0 : !on
            })
            Text("Sync").fontWeight(on ? .bold : .regular).foregroundColor(on ? .primary : .secondary)
        }
    }
}
