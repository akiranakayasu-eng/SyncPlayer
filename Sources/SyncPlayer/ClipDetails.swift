import SwiftUI
import AppKit

/// The selected footage's details: under Footage for the picked clip, and under Layers for the
/// selected layer's clip (Akira 2026-11-26), so the movie can be checked without switching tabs.
struct ClipDetails: View {
    @ObservedObject var model: AppModel
    let id: String
    /// Preview sound for the selected footage: off by default (the operator Mac drives the show speakers).
    @Binding var clipPreviewSound: Bool
    /// The footage details close by clicking the name line, like a folded section (Akira 2026-11-26).
    @AppStorage("ui.fold.clipDetails") private var clipDetailsOpen = true

    /// The selected footage's details are three tabs (Akira 2026-12-04): 0 Preview, 1 Info, 2 Cuts.
    @AppStorage("ui.clipDetailTab") private var clipDetailTab = 0

    /// The footage preview's height (pt), dragged by the line under it (Akira 2026-12-07; it was a Size
    /// slider). The start is 100 pt, the old default. Kept per Mac.
    @AppStorage("ui.clipPreviewH") private var clipPreviewH = 100.0

    var body: some View {
        // The selected footage's details, like the top of After Effects' Project panel: its
        // picture with a preview player, then one property a line (Akira 2026-11-26).
        if let c = model.show.clip(id) {
            let info = model.clipInfo(id)
            VStack(alignment: .leading, spacing: 4) {
                // Click the name line to close or open the details (kept per Mac; Akira 2026-11-26).
                HStack(spacing: 4) {
                    Image(systemName: "chevron.right")
                        .font(.system(size: 9, weight: .bold)).foregroundColor(.secondary)
                        .rotationEffect(.degrees(clipDetailsOpen ? 90 : 0))
                        .frame(width: 10)
                    Text(c.name).font(.caption.bold()).lineLimit(1).truncationMode(.middle)
                    Spacer(minLength: 0)
                }
                .headerBar()   // the same title bar as the other folds, so it reads as one (Akira 2026-12-03)
                .contentShape(Rectangle())
                .onTapGesture { withAnimation(.easeInOut(duration: 0.15)) { clipDetailsOpen.toggle() } }
                .help(clipDetailsOpen ? L("見出しを押すと閉じる（プレビューと情報）", "Click the title to close (preview and info)") : L("見出しを押すと開く", "Click the title to open"))
                if clipDetailsOpen {
                BlenderTabs(items: [(0, "Preview"), (1, "Info")], selection: $clipDetailTab, reorderKey: "clipdetail")
                switch clipDetailTab {
                case 1:
                    if let info {
                        Grid(alignment: .leading, horizontalSpacing: 8, verticalSpacing: 1) {
                            ForEach(Array(info.rows.enumerated()), id: \.offset) { _, r in
                                GridRow {
                                    Text(r.0).foregroundColor(.secondary)
                                    Text(r.1).monospacedDigit().textSelection(.enabled)
                                }
                            }
                        }
                        .font(.caption)
                    } else {
                        Text(L("読み込み中…", "Reading…")).font(.caption).foregroundColor(.secondary)
                    }
                    // The source's folder, shortened; the full path on hover; a click opens it in Finder.
                    Button { model.revealClip(id) } label: {
                        Text(c.path).font(.caption2).foregroundColor(.secondary)
                            .lineLimit(1).truncationMode(.head)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .buttonStyle(.plain)
                    .help(c.path)
                default:
                    if model.showPlaying {
                        // While the show plays, one still picture instead of a player (it costs frames).
                        ClipStill(path: c.path)
                            .id(c.path + "#still")
                            .frame(maxWidth: .infinity)
                            .frame(height: CGFloat(min(max(clipPreviewH, 60), 600)))
                            .background(Color.black)
                            .clipShape(RoundedRectangle(cornerRadius: 4))
                        HeightHandle(height: $clipPreviewH, auto: 100, range: 60...600)
                    } else {
                        ClipPlayerView(path: c.path, sound: $clipPreviewSound, height: $clipPreviewH) { model.revealClip(id) }
                            .id(c.path)   // a new player for each clip, so the last one stops
                    }
                }
                }
            }
            .padding(6)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: UIColors.panel)))
            .contextMenu { Button(L("ソースの場所を Finder で開く", "Reveal Source in Finder")) { model.revealClip(id) } }
        }
    }
}
