import SwiftUI
import AVFoundation

struct PlayerView: UIViewRepresentable {
    let player: AVPlayer
    var cut: ShowFile.Cut? = nil
    func makeUIView(context: Context) -> SliceView { SliceView(player: player, cut: cut) }
    func updateUIView(_ v: SliceView, context: Context) { if v.cut != cut { v.cut = cut } }
}

/// One layer's picture: the whole movie fitted to the screen, or only its Slice (docs/protocol.md "Slices"):
/// the Slice's rectangle fitted like a movie of that aspect, cut by its closed paths (inside shows; invert swaps).
final class SliceView: UIView {
    private let playerLayer = AVPlayerLayer()
    private let maskLayer = CAShapeLayer()
    private var sizeWatch: NSKeyValueObservation?
    var cut: ShowFile.Cut? { didSet { setNeedsLayout() } }

    init(player: AVPlayer, cut: ShowFile.Cut?) {
        self.cut = cut
        super.init(frame: .zero)
        playerLayer.player = player
        layer.addSublayer(playerLayer)
        sizeWatch = player.observe(\.currentItem?.presentationSize, options: [.new]) { [weak self] _, _ in
            DispatchQueue.main.async { self?.setNeedsLayout() }
        }
    }
    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    override func layoutSubviews() {
        super.layoutSubviews()
        CATransaction.begin(); CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }
        let movie = playerLayer.player?.currentItem?.presentationSize ?? .zero
        guard let c = cut, movie.width > 0, movie.height > 0, bounds.width > 0, bounds.height > 0 else {
            playerLayer.videoGravity = .resizeAspect
            playerLayer.frame = bounds
            layer.mask = nil
            return
        }
        let r = SliceView.fit(movie: movie, cut: c, in: bounds)
        let s = r.width / (movie.width * c.w)
        playerLayer.videoGravity = .resize
        playerLayer.frame = CGRect(x: r.minX - c.x * movie.width * s, y: r.minY - c.y * movie.height * s,
                                   width: movie.width * s, height: movie.height * s)
        maskLayer.frame = bounds
        maskLayer.path = SliceView.maskPath(cut: c, in: r)
        layer.mask = maskLayer
    }

    /// Where the Slice's picture goes: its rectangle (movie aspect × w / h) fitted into the screen, centred.
    static func fit(movie: CGSize, cut c: ShowFile.Cut, in b: CGRect) -> CGRect {
        let aspect = (movie.width * c.w) / (movie.height * c.h)
        var w = b.width, h = w / aspect
        if h > b.height { h = b.height; w = h * aspect }
        return CGRect(x: b.midX - w / 2, y: b.midY - h / 2, width: w, height: h)
    }

    /// The outline in screen points: what is inside any closed path (their union, Bezier handles kept); no
    /// closed path = the whole rectangle. Inverted: the rectangle without that union.
    static func maskPath(cut c: ShowFile.Cut, in r: CGRect) -> CGPath {
        let rect = CGPath(rect: r, transform: nil)
        guard !c.paths.isEmpty else { return rect }
        func pt(_ x: Double, _ y: Double) -> CGPoint { CGPoint(x: r.minX + x * r.width, y: r.minY + y * r.height) }
        var union: CGPath?
        for path in c.paths {
            let p = CGMutablePath()
            p.move(to: pt(path[0].x, path[0].y))
            for i in 0..<path.count {
                let a = path[i], b = path[(i + 1) % path.count]
                if a.ox != nil || b.ix != nil {
                    p.addCurve(to: pt(b.x, b.y), control1: pt(a.ox ?? a.x, a.oy ?? a.y), control2: pt(b.ix ?? b.x, b.iy ?? b.y))
                } else {
                    p.addLine(to: pt(b.x, b.y))
                }
            }
            p.closeSubpath()
            // a path that crosses itself shows its inside by the non-zero rule, then joins the others
            let one = p.union(CGMutablePath(), using: .winding)
            union = union.map { $0.union(one) } ?? one
        }
        guard let u = union else { return rect }
        return c.invert ? rect.subtracting(u) : u
    }
}

struct ContentView: View {
    @ObservedObject var model: FollowerModel
    @State private var showInfo = true
    @State private var picking = false
    @State private var showSync = false
    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.black.ignoresSafeArea()
            // first layer is at the back
            if model.useStage {
                StageView(model: model).ignoresSafeArea()
            } else {
                ForEach(model.layers) { l in
                    PlayerView(player: l.player, cut: l.cut).opacity(l.opacity).ignoresSafeArea()
                }
            }
            if showInfo && !model.seats.isEmpty {
                // big seat name, like N on the Mac
                Text(model.seatName).font(.system(size: 120, weight: .heavy, design: .rounded))
                    .foregroundColor(.white.opacity(0.35)).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
                    .padding(24).allowsHitTesting(false)
            }
            if let t = model.identText {
                // N on the master: shown even when the info panel is hidden (the master decides)
                Text(t).font(.system(size: 56, weight: .bold)).multilineTextAlignment(.center)
                    .foregroundColor(.white).padding(24).background(.black.opacity(0.7)).cornerRadius(12)
                    .frame(maxWidth: .infinity, maxHeight: .infinity).allowsHitTesting(false)
            }
            if showInfo {
                VStack(alignment: .leading, spacing: 6) {
                    Text(model.status).font(.headline)
                    Text(model.detail).font(.caption.monospacedDigit())
                    HStack {
                        Button { showSync = true } label: {
                            Label(FollowerModel.syncOn ? "Sync" : "No-Sync", systemImage: "arrow.triangle.2.circlepath")
                        }
                        Menu {
                            ForEach(model.shows, id: \.self) { u in
                                Button(u.deletingPathExtension().lastPathComponent) { model.openShow(u) }
                            }
                            Button("Import folder…") { picking = true }
                            Button("Refresh") { model.refreshShows() }
                        } label: { Label(model.showTitle, systemImage: "film.stack").lineLimit(1).truncationMode(.middle) }
                        if model.screenItems.count > 1 {
                            // This device plays ONE Screen of its seat (the others are not played at all). Pick it here;
                            // the master's Seat Map shows it, and the later pick (here or on the master) wins.
                            Menu {
                                ForEach(model.screenItems) { s in
                                    Button { model.pickScreen(s.id) } label: {
                                        if s.id == model.playingScreen { Label(s.name, systemImage: "checkmark") } else { Text(s.name) }
                                    }
                                }
                            } label: { Label(model.screenItems.first { $0.id == model.playingScreen }?.name ?? "Screen", systemImage: "display") }
                        }
                        if !model.seats.isEmpty {
                            Menu {
                                ForEach(model.seats, id: \.id) { s in
                                    Button { model.chooseSeat(s.id) } label: {
                                        if s.id == model.seatID { Label(s.name, systemImage: "checkmark") } else { Text(s.name) }
                                    }
                                }
                            } label: { Label("Seat \(model.seatName)", systemImage: "rectangle.on.rectangle") }
                        }
                    }.font(.subheadline)
                    // Be the master (no Mac needed): the others on this network follow this device.
                    HStack(spacing: 14) {
                        // Role switch like the Seat menu: shows what this device is now; pick the other to change.
                        // No-Sync: this device plays alone, there is no master or follower (same as Mac and Windows).
                        if !FollowerModel.syncOn {
                            Label("No-Sync", systemImage: "arrow.triangle.2.circlepath").bold()
                        } else {
                        Menu {
                            Button { if model.isMaster { model.stopMaster() } } label: {
                                if !model.isMaster { Label("Follower", systemImage: "checkmark") } else { Text("Follower") }
                            }
                            Button { if !model.isMaster { model.becomeMaster() } } label: {
                                if model.isMaster { Label("Master", systemImage: "checkmark") } else { Text("Master") }
                            }
                        } label: {
                            Label(model.isMaster ? "Master" : "Follower", systemImage: model.isMaster ? "crown" : "arrow.triangle.2.circlepath")
                        }
                        }
                        if model.isMaster {
                            // How long the common loop is: the longest movie, or the length of the one picked (same meaning as the Mac's Loop menu).
                            Menu {
                                Button { model.chooseLoopClip(nil) } label: {
                                    if model.loopClipID == nil { Label("Longest clip", systemImage: "checkmark") } else { Text("Longest clip") }
                                }
                                Divider()
                                ForEach(model.loopItems) { c in
                                    Button { model.chooseLoopClip(c.id) } label: {
                                        let t = "\(c.name)  " + String(format: "%.1f s", c.seconds)
                                        if model.loopClipID == c.id { Label(t, systemImage: "checkmark") } else { Text(t) }
                                    }
                                }
                            } label: { Image(systemName: "repeat") }
                            Button { model.jumpToStart() } label: { Image(systemName: "backward.end.fill") }
                            Button { model.jump(by: -5) } label: { Image(systemName: "gobackward.5") }
                            Button { model.togglePlay() } label: { Image(systemName: model.masterPlaying ? "pause.fill" : "play.fill") }
                            Button { model.jump(by: 5) } label: { Image(systemName: "goforward.5") }
                        }
                    }.font(.title3).padding(.vertical, 2)
                    if model.layerRows.isEmpty {
                        ForEach(Array(model.layerInfo.enumerated()), id: \.offset) { _, t in
                            Text("Layer " + t).font(.caption.monospacedDigit())
                        }
                    } else {
                        // Tap a layer to give it another movie of the show (same as the Mac's Layers → movie of a layer).
                        ForEach(model.layerRows) { r in
                            Menu {
                                ForEach(model.clipChoices) { c in
                                    Button { model.pickLayerClip(r.id, c.id) } label: {
                                        if c.id == r.clipID { Label(c.name, systemImage: "checkmark") } else { Text(c.name) }
                                    }
                                }
                            } label: { Text("Layer " + r.text + " ▾").font(.caption.monospacedDigit()) }
                        }
                    }
                    if !model.devices.isEmpty {
                        // every machine, from the master (docs/protocol.md "Device list")
                        Text("Devices \(model.devices.count)").font(.caption.bold()).padding(.top, 4)
                        ForEach(Array(model.deviceLines.enumerated()), id: \.offset) { _, t in
                            Text(t).font(.caption.monospacedDigit()).lineLimit(1)
                        }
                    }
                    Text("SyncFollower \(FollowerModel.version)  (triple-tap: hide)").font(.caption2).opacity(0.7)
                }
                .padding(8).background(.black.opacity(0.6)).cornerRadius(8).padding(12)
            }
        }
        .onTapGesture(count: 3) { showInfo.toggle(); model.listShown = showInfo }
        .statusBarHidden(true)
        .sheet(isPresented: $showSync) { SyncSettingsView() }
        .fileImporter(isPresented: $picking, allowedContentTypes: [.folder]) { r in
            if case .success(let u) = r { model.importFolder(u) }
        }
    }
}
