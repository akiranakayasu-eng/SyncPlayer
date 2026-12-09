import SwiftUI
import AppKit

/// Debug: the per-clip status, one row each.
struct DebugPanel: View {
    @ObservedObject var model: AppModel
    /// Debug rows: wrap long lines (default) or keep one line with "…" at the end; kept per Mac.
    @AppStorage("ui.debugWrap") private var debugWrap = true

    var body: some View {
        StatusText(status: model.status, wrap: debugWrap)
    }
}

/// The buttons of Debug, at the right of the tab row.
struct DebugTools: View {
    @ObservedObject var model: AppModel
    let status: StatusModel
    /// Debug rows: wrap long lines (default) or keep one line with "…" at the end; kept per Mac.
    @AppStorage("ui.debugWrap") private var debugWrap = true

    var body: some View {
        // One row wherever it is put: in a column (a narrow area) loose buttons stacked into three rows.
        HStack(spacing: 6) {
            Button { debugWrap.toggle() } label: { Image(systemName: "text.alignleft") }
                .buttonStyle(BlenderButtonStyle(selected: debugWrap)).font(.caption)
                .help(debugWrap ? L("折り返し中: 長い行を複数行で全部見せる。押すと 1 行に省略（…）", "Wrapping: long lines show in full over several rows. Click for one line with …")
                                : L("1 行に省略中（…）: 全文は行にポインタを乗せるか選択。押すと折り返す", "One line with …: hover or select a row for the full text. Click to wrap"))
            Button { StatusText.copyAll(status) } label: { Image(systemName: "doc.on.doc") }
                .buttonStyle(BlenderButtonStyle()).font(.caption)
                .help(L("Debug の全文をコピー（報告に貼れる）", "Copy the whole Debug text (to paste in a report)"))
            Button { model.clearCounts() } label: { Label(L("数を 0 に", "Clear"), systemImage: "eraser") }
                .buttonStyle(BlenderButtonStyle()).font(.caption)
                .help(L("jumps・loops・dropped の数を 0 に戻す（再生には影響しない）。この画面は今の状態を毎回描き直すので、たまるのはこの数だけ", "Set jumps, loops and dropped back to 0 (playback is not affected). The rest is redrawn from the current state, so only these counts add up"))
        }
    }
}

struct StatusText: View {
    @ObservedObject var status: StatusModel
    var wrap = true
    /// Every row (and its "→ fix") as plain text on the clipboard.
    static func copyAll(_ status: StatusModel) {
        var out = status.lines.map { $0.text + ($0.fix.map { "\n  → " + $0 } ?? "") }
        if !status.headlineFull.isEmpty { out.insert(status.headlineFull, at: 0) }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(out.joined(separator: "\n"), forType: .string)
    }
    var body: some View {
        ScrollView(.vertical) {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(status.lines) { l in
                    StatusRow(line: l, wrap: wrap)
                        .background(l.id % 2 == 0 ? Color.secondary.opacity(0.08) : Color.clear)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: UIColors.panel)))
    }
}

/// The note above the rows: the same marks and colors as the rows themselves (Akira 2026-12-03).
struct DebugLegend: View {
    private func item(_ level: Int, _ words: String) -> some View {
        HStack(spacing: 3) {
            StatusMark(level: level)
            Text(words)
        }
    }
    var body: some View {
        HStack(spacing: 8) {
            item(1, L("よい", "OK"))
            item(2, L("見ておく", "check"))
            item(3, L("直す", "fix"))
            Text(L("→ のあとが対処", "After → is what to do"))
        }
        .font(.caption).foregroundColor(.secondary)
        .lineLimit(1).truncationMode(.tail)
        .fixedSize(horizontal: false, vertical: true)
    }
}

/// The mark and color of a row's level (1 good, 2 check, 3 fix, 0 plain).
struct StatusMark: View {
    let level: Int
    var color: Color {
        switch level {
        case 1: return Color(nsColor: UIColors.ok)
        case 2: return Color(nsColor: UIColors.warn)
        case 3: return Color(nsColor: UIColors.bad)
        default: return .secondary
        }
    }
    var name: String {
        switch level {
        case 1: return "checkmark.circle.fill"
        case 2: return "exclamationmark.triangle.fill"
        case 3: return "xmark.octagon.fill"
        default: return "circle"
        }
    }
    var body: some View {
        Image(systemName: name).foregroundColor(color)
            .font(.system(size: 10)).frame(width: 14)
            .opacity(level == 0 ? 0.35 : 1)
    }
}

/// One row: a coloured mark, the line (wrapped by default), and below it what to do when something is wrong.
struct StatusRow: View {
    let line: StatusLine
    var wrap = true
    var color: Color {
        switch line.level {
        case 1: return Color(nsColor: UIColors.ok)
        case 2: return Color(nsColor: UIColors.warn)
        case 3: return Color(nsColor: UIColors.bad)
        default: return .secondary
        }
    }
    var body: some View {
        VStack(alignment: .leading, spacing: 1) {
            HStack(alignment: .firstTextBaseline, spacing: 6) {
                StatusMark(level: line.level)
                Text(line.text)
                    .font(.system(size: 11, weight: line.level >= 2 ? .semibold : .regular, design: .monospaced))
                    .foregroundColor(line.level == 3 ? Color(nsColor: UIColors.bad) : .primary)
                    .lineLimit(wrap ? nil : 1).truncationMode(.tail)
                    .fixedSize(horizontal: false, vertical: true)
                    .multilineTextAlignment(.leading)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .textSelection(.enabled)
            }
            if let fix = line.fix {
                Text("→ " + fix)
                    .font(.system(size: 11))
                    .foregroundColor(color)
                    .lineLimit(wrap ? nil : 1).truncationMode(.tail)
                    .fixedSize(horizontal: false, vertical: true)
                    .multilineTextAlignment(.leading)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.leading, 20)
                    .textSelection(.enabled)
            }
        }
        .padding(.horizontal, 4).padding(.vertical, 2)
        .frame(maxWidth: .infinity, alignment: .leading)
        .help(wrap ? "" : line.text + (line.fix.map { "\n→ " + $0 } ?? ""))
    }
}
