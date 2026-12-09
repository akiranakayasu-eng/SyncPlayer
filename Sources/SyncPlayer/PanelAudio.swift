import SwiftUI
import AppKit

/// Audio: which movie's sound goes to which output of this Mac.
struct AudioPanel: View {
    @ObservedObject var model: AppModel

    var body: some View {
        ScrollView { AudioSoundsList(model: model, inTab: true) }
    }
}

/// The seat's sounds: a button (the first movie's name and how many more) that opens the list.
/// One row per sound: mute, movie, volume, output device, remove. "Add a sound" adds a row.
struct AudioSoundsList: View {
    @ObservedObject var model: AppModel
    /// In the Audio tab (full width, scrolls) instead of the old popover (Akira 2026-12-07).
    var inTab = false
    @State private var devices: [AudioDevices.Device] = []

    private func deviceName(_ uid: String?) -> String {
        guard let uid else { return L("システムの出力", "System output") }
        return devices.first { $0.id == uid }?.name ?? L("（この Mac に無い出力）", "(not on this Mac)")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            // The header is the master switch of the whole Seat's sound (Akira 2026-12-07: make it clear that it
            // is the whole): a larger icon, bigger bold title and its own band, like a master fader strip; the
            // rows below are the single movies.
            HStack(spacing: 10) {
                Button { model.setAudio(!model.viewAudioOn) } label: {
                    Image(systemName: model.viewAudioOn ? "speaker.wave.3.fill" : "speaker.slash.fill")
                        .font(.system(size: 18))
                        .foregroundColor(model.viewAudioOn ? .primary : .secondary).frame(width: 28, height: 24)
                }
                .buttonStyle(BlenderButtonStyle())
                .help(model.isViewingOtherSeat ? L("Seat \(model.viewSeatName) の音の入／切（その Seat の PC で鳴る）", "Sound on/off for Seat \(model.viewSeatName) (plays on that seat's PC)") : model.audioOn ? L("この Mac で音を出している（A キーで消す）", "Sound on for this Mac (A to mute)") : L("この Mac では音を出さない（A キーで出す）", "Sound off for this Mac (A to turn on)"))
                VStack(alignment: .leading, spacing: 1) {
                    Text(model.isViewingOtherSeat ? "Audio · Seat \(model.viewSeatName)" : "Audio").font(.system(size: 14, weight: .bold))
                        .foregroundColor(model.isViewingOtherSeat ? Color(nsColor: UIColors.seatEdit) : .primary)
                    Text(L("全体（この Seat の全 Screen の音）", "Master (all Screens of this Seat)")).font(.caption2).foregroundColor(.secondary)
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 8).padding(.vertical, 6)
            .background(RoundedRectangle(cornerRadius: 6).fill(Color.primary.opacity(0.08)))
            // Sound exists only for movies on this seat's Layers (Akira 2026-12-07): one row per such movie, a switch each.
            if model.viewAudioChoices.isEmpty {
                Text(L("この Seat の Layer に映像がありません。音は Layer にある映像からだけ出せます", "No movie on this seat's layers. Sound can only come from movies on a layer")).font(.caption).foregroundColor(.secondary)
            }
            ForEach(model.viewAudioChoices) { c in
                row(model.viewSounds.first { $0.clip == c.id }, clip: c)
            }
            Text(L("音が出るのは、この Seat の Layer にある映像だけです。出力先の一覧は、この画面を開いたときのものです。", "Only movies on this seat's layers can play sound. The output list is from when this window opened."))
                .font(.caption2).foregroundColor(.secondary).fixedSize(horizontal: false, vertical: true)
        }
        .padding(inTab ? 4 : 12)
        .frame(width: inTab ? nil : 520, alignment: .leading)
        .frame(maxWidth: inTab ? .infinity : nil, alignment: .leading)
        .onAppear { devices = AudioDevices.outputs() }
    }

    /// Change this movie's sound row, making it first if it has none.
    private func edit(_ clip: String, _ f: @escaping (inout SeatSound) -> Void) {
        model.editSounds { l in
            if let k = l.firstIndex(where: { $0.clip == clip }) { f(&l[k]) } else { var n = SeatSound(clip: clip); f(&n); l.append(n) }
        }
    }

    /// A pulldown of the output devices; nil = the system's output.
    private func deviceMenu(current: String?, width: CGFloat, help: String, pick: @escaping (String?) -> Void) -> some View {
        Menu {
            Button { pick(nil) } label: {
                Label(L("システムの出力", "System output"), systemImage: current == nil ? "checkmark" : "speaker")
            }
            Divider()
            ForEach(devices) { d in
                Button { pick(d.id) } label: {
                    Label(d.name, systemImage: current == d.id ? "checkmark" : "speaker")
                }
            }
        } label: {
            Label(deviceName(current), systemImage: "hifispeaker").lineLimit(1)
        }
        .menuStyle(.borderlessButton)
        .frame(width: width)
        .help(help)
    }

    private func row(_ cur: SeatSound?, clip c: Clip) -> some View {
        let s = cur ?? SeatSound(clip: c.id)
        let on = cur != nil && cur?.muted != true
        return HStack(spacing: 6) {
            Button { if cur == nil { edit(c.id) { _ in } } else { edit(c.id) { $0.muted = ($0.muted == true) ? nil : true } } } label: {
                Image(systemName: on ? "speaker.wave.2.fill" : "speaker.slash").frame(width: 18)
                    .foregroundColor(on ? .primary : .secondary)
            }
            .buttonStyle(BlenderButtonStyle())
            .help(on ? L("この映像の音を出している。押すと消す", "This movie's sound plays. Press to mute it") : L("この映像の音は出さない。押すと出す", "This movie's sound is off. Press to play it"))
            Label(c.name, systemImage: "waveform").lineLimit(1).truncationMode(.middle)
                .frame(minWidth: 140, maxWidth: inTab ? 420 : 140, alignment: .leading)
                .foregroundColor(on ? .primary : .secondary)
            Text(model.screensUsing(c.id)).font(.caption2).foregroundColor(.secondary).lineLimit(1)
                .frame(width: 70, alignment: .leading)
                .help(L("この映像を使っている Screen", "The Screens that use this movie"))
            Group {
                if s.splitVolume {
                    Text("L").font(.caption2.bold()).foregroundColor(.secondary)
                    Slider(value: Binding(get: { s.level }, set: { v in edit(c.id) { $0.volume = v } }), in: 0...1)
                        .frame(width: 52)
                        .help(L("左（L）の音量", "Left (L) volume"))
                    Text("R").font(.caption2.bold()).foregroundColor(.secondary)
                    Slider(value: Binding(get: { s.levelR }, set: { v in edit(c.id) { $0.volumeR = v } }), in: 0...1)
                        .frame(width: 52)
                        .help(L("右（R）の音量", "Right (R) volume"))
                    Text("\(Int((s.level * 100).rounded()))/\(Int((s.levelR * 100).rounded()))%").font(.caption2.monospacedDigit())
                        .frame(width: 50, alignment: .trailing)
                } else {
                    Slider(value: Binding(get: { s.level }, set: { v in edit(c.id) { $0.volume = v } }), in: 0...1)
                        .frame(width: 90)
                        .help(L("この音の音量（左右同じ）", "Volume of this sound (both channels)"))
                    Text("\(Int((s.level * 100).rounded()))%").font(.caption.monospacedDigit()).frame(width: 38, alignment: .trailing)
                }
                Button { edit(c.id) { $0.volumeR = $0.splitVolume ? nil : $0.level } } label: {
                    Image(systemName: s.splitVolume ? "link.badge.plus" : "link").frame(width: 16)
                }
                .buttonStyle(BlenderButtonStyle())
                .help(s.splitVolume ? L("左右の音量を 1 本にそろえる（L の値に）", "Join L and R into one volume (the L value)")
                                    : L("左右（L / R）の音量を別々にする", "Set the L and R volumes separately"))
                if s.deviceR != nil {
                    Text("L").font(.caption2.bold()).foregroundColor(.secondary)
                    deviceMenu(current: s.device, width: 74, help: L("左（L）の出力先", "Where the left (L) channel plays")) { u in edit(c.id) { $0.device = u } }
                    Text("R").font(.caption2.bold()).foregroundColor(.secondary)
                    deviceMenu(current: s.deviceR == SeatSound.systemOutput ? nil : s.deviceR, width: 74, help: L("右（R）の出力先", "Where the right (R) channel plays")) { u in edit(c.id) { $0.deviceR = u ?? SeatSound.systemOutput } }
                } else {
                    deviceMenu(current: s.device, width: 120, help: L("この音の出力先（スピーカー・HDMI・Bluetooth など）", "Where this sound plays (speakers, HDMI, Bluetooth...)")) { u in edit(c.id) { $0.device = u } }
                }
                Button { edit(c.id) { $0.deviceR = ($0.deviceR == nil) ? ($0.device ?? SeatSound.systemOutput) : nil } } label: {
                    Image(systemName: s.deviceR != nil ? "hifispeaker.2.fill" : "hifispeaker.2").frame(width: 16)
                }
                .buttonStyle(BlenderButtonStyle())
                .help(s.deviceR != nil ? L("左右を 1 つの出力先にそろえる（L の出力先に）", "Join L and R on one output (the L device)")
                                       : L("左右（L / R）を別々の出力先にする", "Send L and R to different outputs"))
            }
            .disabled(cur == nil)
            .opacity(cur == nil ? 0.45 : 1)
        }
    }
}
