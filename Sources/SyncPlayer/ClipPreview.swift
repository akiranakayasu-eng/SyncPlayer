import AVFoundation
import AVKit
import Combine
import SwiftUI

/// The selected footage's own player, apart from the show (it does not move the show's time or the
/// other Macs). Controls are ours, After Effects style: a play / pause button, a seek slider and
/// "now / length" (Akira 2026-12-07; the old AVKit inline controls are gone).
///
/// Sound is off unless `sound` is on. Off means the audio tracks are disabled, not just muted, so no
/// AudioQueue is made (muted players running AudioQueues caused the v0.3.3 freeze).
final class ClipPlayback: ObservableObject {
    let player: AVPlayer
    @Published var time = 0.0
    @Published var duration = 0.0
    @Published var playing = false
    private var sound = false
    private var cancels: [AnyCancellable] = []
    private var timeToken: Any?

    init(path: String, sound: Bool) {
        let item = AVPlayerItem(url: URL(fileURLWithPath: path))
        player = AVPlayer(playerItem: item)
        player.actionAtItemEnd = .pause
        self.sound = sound
        // Tracks arrive once the item has read the file; set them then, and again on a toggle.
        cancels.append(item.publisher(for: \.tracks).receive(on: DispatchQueue.main).sink { [weak self] _ in self?.applySound() })
        cancels.append(item.publisher(for: \.duration).receive(on: DispatchQueue.main).sink { [weak self] d in
            let v = d.seconds
            self?.duration = v.isFinite && v > 0 ? v : 0
        })
        cancels.append(player.publisher(for: \.timeControlStatus).receive(on: DispatchQueue.main).sink { [weak self] st in
            self?.playing = st != .paused
        })
        timeToken = player.addPeriodicTimeObserver(forInterval: CMTime(value: 1, timescale: 20), queue: .main) { [weak self] t in
            guard let self, !self.scrubbing else { return }
            let v = t.seconds
            if v.isFinite { self.time = v }
        }
        applySound()
    }

    /// While the slider is held, the player's own time does not move it.
    var scrubbing = false

    func setSound(_ on: Bool) { if on != sound { sound = on; applySound() } }

    private func applySound() {
        guard let item = player.currentItem else { return }
        for t in item.tracks where t.assetTrack?.mediaType == .audio { t.isEnabled = sound }
        player.isMuted = !sound
    }

    func toggle() {
        if player.timeControlStatus != .paused { player.pause(); return }
        if duration > 0, time >= duration - 0.05 { seek(0) }
        player.play()
    }

    func seek(_ t: Double) {
        time = min(max(0, t), duration > 0 ? duration : t)
        player.seek(to: CMTime(seconds: time, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero)
    }

    func stop() {
        player.pause()
        cancels = []
        if let t = timeToken { player.removeTimeObserver(t); timeToken = nil }
        player.replaceCurrentItem(with: nil)
    }

    /// "0:01.2" (minutes, seconds, tenths).
    static func clock(_ t: Double) -> String {
        let v = max(0, t)
        return String(format: "%d:%04.1f", Int(v) / 60, v.truncatingRemainder(dividingBy: 60))
    }
}

/// The picture only (no controls); the bar is `ClipControls`.
struct ClipVideo: NSViewRepresentable {
    let playback: ClipPlayback

    final class Coordinator { let playback: ClipPlayback; init(_ p: ClipPlayback) { playback = p } }
    func makeCoordinator() -> Coordinator { Coordinator(playback) }

    func makeNSView(context: Context) -> AVPlayerView {
        let v = AVPlayerView()
        v.player = playback.player
        v.controlsStyle = .none
        v.showsFullScreenToggleButton = false
        v.showsSharingServiceButton = false
        v.videoGravity = .resizeAspect
        return v
    }

    func updateNSView(_ v: AVPlayerView, context: Context) {}

    static func dismantleNSView(_ v: AVPlayerView, coordinator: Coordinator) {
        // Not inside SwiftUI's own update: taking the player away makes AVKit re-aim the keyboard focus,
        // which started a nested layout pass and aborted the app (crash report 2026-12-04 20:39). Later, on the next turn.
        coordinator.playback.stop()
        DispatchQueue.main.async { v.player = nil }
    }
}

/// Play / pause, a seek slider and "now / length", and the sound and folder icons.
struct ClipControls: View {
    @ObservedObject var playback: ClipPlayback
    @Binding var sound: Bool
    let reveal: () -> Void
    var body: some View {
        HStack(spacing: 6) {
            IconButton(playback.playing ? "pause.fill" : "play.fill",
                       playback.playing ? L("停止", "Pause") : L("再生（プレビューだけ。展示の時刻は動かない）", "Play (preview only; the show's time does not move)")) { playback.toggle() }
            Slider(value: Binding(get: { playback.time }, set: { playback.seek($0) }),
                   in: 0...max(0.01, playback.duration),
                   onEditingChanged: { playback.scrubbing = $0 })
                .controlSize(.small)
                .disabled(playback.duration <= 0)
            Text("\(ClipPlayback.clock(playback.time)) / \(ClipPlayback.clock(playback.duration))")
                .font(.system(size: 10, design: .monospaced)).foregroundColor(.secondary)
                .fixedSize()
            IconButton(sound ? "speaker.wave.2" : "speaker.slash",
                       L("プレビューの音（既定は切。入れると展示のスピーカーからも出る）", "Preview sound (off by default; when on it plays through the show's speakers)")) { sound.toggle() }
            IconButton("folder", L("ソースの場所を Finder で開く", "Reveal Source in Finder"), action: reveal)
        }
    }
}

/// The picture, its bar, and the line under it that is dragged to change the picture's height
/// (like the line under the Layers and Footage lists). A new instance for each clip (the caller gives it an id).
struct ClipPlayerView: View {
    @Binding var sound: Bool
    @Binding var height: Double
    let reveal: () -> Void
    @StateObject private var playback: ClipPlayback
    init(path: String, sound: Binding<Bool>, height: Binding<Double>, reveal: @escaping () -> Void) {
        _sound = sound; _height = height; self.reveal = reveal
        _playback = StateObject(wrappedValue: ClipPlayback(path: path, sound: sound.wrappedValue))
    }
    var body: some View {
        VStack(spacing: 4) {
            // A fixed height: the player fits the picture inside (black bars), so tall movies and a
            // wide column never push its controls out (check 61 M3).
            ClipVideo(playback: playback)
                .frame(maxWidth: .infinity)
                .frame(height: CGFloat(min(max(height, 60), 600)))
                .background(Color.black)
                .clipShape(RoundedRectangle(cornerRadius: 4))
                .onChange(of: sound) { playback.setSound($0) }
            ClipControls(playback: playback, sound: $sound, reveal: reveal)
            HeightHandle(height: $height, auto: 100, range: 60...600)
        }
    }
}

/// The small preview in the "replace the clip" popup: the picture with a play / pause button and a
/// seek slider, no sound.
struct ClipHoverPreview: View {
    @StateObject private var playback: ClipPlayback
    @State private var sound = false
    init(path: String) { _playback = StateObject(wrappedValue: ClipPlayback(path: path, sound: false)) }
    var body: some View {
        VStack(spacing: 2) {
            ClipVideo(playback: playback)
            HStack(spacing: 4) {
                IconButton(playback.playing ? "pause.fill" : "play.fill", playback.playing ? L("停止", "Pause") : L("再生", "Play")) { playback.toggle() }
                Slider(value: Binding(get: { playback.time }, set: { playback.seek($0) }),
                       in: 0...max(0.01, playback.duration), onEditingChanged: { playback.scrubbing = $0 })
                    .controlSize(.mini).disabled(playback.duration <= 0)
            }.padding(.horizontal, 4)
        }
    }
}

/// While the show plays, the footage preview is one still picture instead of a player: a player
/// beside the show cost about 1000 dropped frames a minute in the Pro test (2026-11-26, 16 clips:
/// 4089 vs 2000 in 4 min, draw 38 vs 55 fps at the lowest). The picture is read once, in the background.
struct ClipStill: View {
    let path: String
    @State private var image: NSImage?

    var body: some View {
        ZStack {
            Color.black
            if let image { Image(nsImage: image).resizable().aspectRatio(contentMode: .fit) }
            VStack {
                Spacer()
                Text(L("再生中は静止画（止めるとプレビューできる）", "Still while playing (stop to preview)"))
                    .font(.caption2).foregroundColor(.white.opacity(0.8))
                    .padding(.horizontal, 6).padding(.vertical, 2)
                    .background(Color.black.opacity(0.6), in: RoundedRectangle(cornerRadius: 3))
                    .padding(4)
            }
        }
        .task(id: path) {
            let g = AVAssetImageGenerator(asset: AVURLAsset(url: URL(fileURLWithPath: path)))
            g.appliesPreferredTrackTransform = true
            g.maximumSize = CGSize(width: 640, height: 640)
            if let cg = try? await g.image(at: CMTime(seconds: 0.5, preferredTimescale: 600)).image {
                image = NSImage(cgImage: cg, size: NSSize(width: cg.width, height: cg.height))
            }
        }
    }
}
