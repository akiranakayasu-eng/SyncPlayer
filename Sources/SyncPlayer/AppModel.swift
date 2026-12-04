import AppKit
import SwiftUI
import UniformTypeIdentifiers
import ServiceManagement
import AVFoundation

/// Fast-changing numbers for the control window (kept apart so the whole window is not redrawn 5 times a second).
final class StatusModel: ObservableObject {
    @Published var position = 0.0
    @Published var duration = 0.0
    @Published var playing = false
    @Published var isMaster = false
    /// The "詳しい状態" box: one row each, coloured by level, with what to do when something is wrong.
    @Published var lines: [StatusLine] = []
    /// One line at the top of the control window: what this Mac is doing now, in words.
    @Published var headline = ""
    /// The same with every detail, for the Debug tab and the tooltip (the top bar shows the short one).
    @Published var headlineFull = ""
    /// 0 stopped / idle, 1 playing in step, 2 needs a look (waiting, master gone, clock still learning).
    @Published var tone = 0
}

/// One row of the detailed status. level: 0 plain, 1 good, 2 look at it, 3 problem.
struct StatusLine: Equatable, Identifiable {
    var id = 0
    var text: String
    var level = 0
    var fix: String? = nil
}

/// A row of the Footage list: a folder (with its movie count) or a movie.
enum FootageRow: Identifiable {
    case folder(Folder, Int)
    case clip(Clip, inFolder: Bool)
    var id: String { switch self { case .folder(let f, _): return "folder:" + f.id; case .clip(let c, _): return c.id } }
}

/// A row of the Layers list: a folder (movie count, all hidden) or a layer.
enum LayerRow: Identifiable {
    case folder(Folder, count: Int, allHidden: Bool)
    case layer(Layer, inFolder: Bool)
    var id: String { switch self { case .folder(let f, _, _): return "folder:" + f.id; case .layer(let l, _): return l.id } }
}

/// The app: the show, the playback (transport + master/follower), the output windows and the control window.
final class AppModel: ObservableObject {
    var opts: Options
    let transport = Transport()
    let status = StatusModel()

    @Published var show = Show() { didSet { showDidChange(oldValue) } }
    @Published var selectedOutput: String? = nil { didSet { if selectedOutput != oldValue { layerPicks = []; layerDeselected = false; fixSelection(); redrawOverlays() } } }
    @Published var selectedLayer: String? = nil {
        didSet {
            if selectedLayer != oldValue { selectedHandle = 0; redrawOverlays() }
            if selectedLayer != nil { layerDeselected = false; selectedLayerFolder = nil }
            // Chosen from the preview, L or a menu (not a click in the list): the ⌘/⇧ group and
            // the delete target no longer match what is shown (check 39).
            if !rowClicking && selectedLayer != oldValue { layerPicks = []; deleteTarget = nil; arrowTarget = nil }
        }
    }
    private var rowClicking = false
    /// Nothing is selected on purpose (a click on empty space in the preview, or the selected layer
    /// was hidden; Akira 2026-12-03): fixSelection does not pick the front layer again.
    private var layerDeselected = false
    /// Select nothing, like Illustrator's click on empty artboard / Deselect All.
    func deselectLayers() {
        layerDeselected = true
        layerPicks = []
        selectedLayer = nil
        redrawOverlays()
    }
    /// Several layers picked with ⌘ / ⇧ click (empty = just selectedLayer). Same for clips.
    @Published var layerPicks: Set<String> = []
    @Published var selectedClip: String? = nil
    /// The Cut selected under the selected footage.
    @Published var selectedCut: String? = nil
    @Published var clipPicks: Set<String> = []
    @Published var editMode: EditMode = .none { didSet { selectedHandle = 0; bezierAnchor = 0; redrawOverlays() } }
    /// Bezier mode: the mesh point whose handles show.
    var bezierAnchor = 0
    @Published var selectedHandle = 0 { didSet { redrawOverlays() } }
    @Published var isMaster = false
    @Published var audioOn = false
    /// The .syncshow opened or saved; changes are written to it as well as to current.syncshow.
    @Published var showFile: String? = nil {
        didSet {
            let prev = UserDefaults.standard.string(forKey: "showFile")
            updateRepresented(); UserDefaults.standard.set(showFile, forKey: "showFile")
            // "The last write failed" belongs to the file it was about: cleared when another file is
            // opened (not when the start goes back to the same file).
            if let f = showFile, f != prev { UserDefaults.standard.set(false, forKey: "showFileBehind") }
        }
    }
    /// What showFile holds now (so opening a file does not rewrite it unchanged).
    private var fileShow: Show?
    @Published var screenNames: [String] = []
    /// "Display 1 (1920×1080)" for the picker, in English for both languages (the full names are too long for the side column).
    @Published var screenShort: [String] = []

    var master: Master?
    var follower: Follower?
    private(set) var outputs: [String: OutputWindow] = [:]
    var control: NSWindow?
    var preview: PictureView?
    var previewBox: AspectBox?
    /// The preview's zoom (nil = fit), shown and chosen under the preview.
    @Published var previewZoom: Double?
    func setPreviewZoom(_ z: Double?) { previewBox?.setZoom(z) }
    /// Zoom the preview to the selected layer (its corners and mesh), at about 90 % so the other
    /// layers show around it (Akira 2026-11-26).
    func fitPreviewToLayer() {
        guard let i = selectedLayerIndex, let box = previewBox else { notify(L("レイヤーを選んでください", "Select a layer")); return }
        guard let r = layerBox(show.outputs[i.o].layers[i.l], viewAspect: box.aspect) else { return }
        box.focus(r)
    }

    /// Width over height of the picture a layer places: its movie, or the part of it a Cut takes
    /// (16:9 while the movie's size is not known yet).
    func layerAspect(_ l: Layer) -> Double {
        let a = transport.frames[l.clipID]?.aspect ?? 0
        let video = a > 0 ? a : 16.0 / 9.0
        return show.cut(of: l)?.aspect(video: video) ?? video
    }

    /// Where a layer lands in its output (normalized, 0,0 bottom-left): the box around its corners and mesh.
    func layerBox(_ l: Layer, viewAspect: Double) -> CGRect? {
        let s = l.look
        let video = layerAspect(l)
        let q = Warp.corners(s, viewAspect: viewAspect, videoAspect: video)
        let H = Warp.Homography(q), m = s.meshOffsets, P = Warp.Place(s, corners: q, viewAspect: viewAspect)
        var lo = SIMD2<Double>(.infinity, .infinity), hi = -lo
        for j in 0...s.meshRows {
            for k in 0...s.meshCols { let p = P.map(Warp.meshNode(s, H, m, k, j)); lo = pointwiseMin(lo, p); hi = pointwiseMax(hi, p) }
        }
        guard lo.x.isFinite, hi.x > lo.x, hi.y > lo.y else { return nil }
        return CGRect(x: lo.x, y: lo.y, width: hi.x - lo.x, height: hi.y - lo.y)
    }

    /// Layer name and file name, large, on every visible layer of the preview and the outputs
    /// (T, or the tag under the preview; this Mac only. Akira 2026-11-26).
    @Published var showLabels = false { didSet { redrawOverlays() } }
    /// The hand tool (P, the hand in the toolbar): a left drag in the preview pans it. Without it a
    /// left drag edits the selected layer (E), like Illustrator's selection tool (Akira 2026-12-02;
    /// B, the outline switch, is folded into E). Only on the preview.
    @Published var handTool = false {
        didSet {
            redrawOverlays()
            if let ov = preview?.overlay { ov.window?.invalidateCursorRects(for: ov) }
        }
    }
    /// The preview's background behind the layers: 0 black, 1 white, 2 transparency grid (Akira
    /// 2026-12-03). Only the preview; the Screens stay black. Kept between launches.
    @Published var previewBackground = UserDefaults.standard.integer(forKey: "previewBackground") {
        didSet {
            preview?.renderer.background = previewBackground
            UserDefaults.standard.set(previewBackground, forKey: "previewBackground")
        }
    }
    var showHelp = false
    /// Info text on windowed outputs (shown unless I hides it).
    var infoHidden = false
    /// Info text on full-screen outputs (hidden unless I or H shows it, so an exhibition shows only the picture).
    var infoOnFull = false
    private var cursorHidden = false
    /// Keeps the display and the Mac awake while playing or while an output is full screen.
    private var awake: NSObjectProtocol?

    /// "0.3.3 (abc1234)": the release and the commit it was built from.
    static let version: String = {
        let i = Bundle.main.infoDictionary
        let short = i?["CFBundleShortVersionString"] as? String ?? "dev"
        let build = i?["CFBundleVersion"] as? String
        return build.map { "\(short) (\($0))" } ?? short
    }()

    /// The followers the master hears (for the list of all Macs on the master).
    @Published private(set) var peers: [Master.Peer] = []
    private var peersAt = 0.0
    /// Follower: every machine the master lists (docs/protocol.md "Device list"), the master first, this Mac
    /// included; nil when the master gives none (an older version) or it has not answered for 6 s.
    @Published private(set) var masterDevices: [DeviceInfo]?
    private var masterDevicesAt = 0.0
    /// The machines other than this Mac in the master's list (a follower's Connected Macs), master first.
    var otherDevices: [DeviceInfo] {
        guard let all = masterDevices else { return [] }
        var skipped = false
        return all.filter { i in
            if !skipped, i.master != true, i.name == opts.name, i.seat == nil || i.seat == show.seat.name { skipped = true; return false }
            return true
        }
    }
    private var devicesSentAt = 0.0
    /// Sends from this Mac do not reach the network (no Local Network permission, or no network).
    @Published private(set) var netBlocked = false
    /// The command port (ControlCommands.swift): open or not, why it could not open, last command.
    let controlPort = ControlPort()
    @Published var controlOn = false
    @Published var controlError: String?
    @Published var controlLastAt = 0.0
    private var probe: UDPSocket?
    private let started = hostNow()
    private var fullBefore: Set<String> = []
    /// Large Mac name and screen number on every output (N key). On the master it also shows them on every Mac.
    @Published var showIdent = false
    /// An open / save panel is up (full-screen outputs stay down meanwhile).
    private var panelOpen = false
    /// S brought the control window above a full-screen output on its screen.
    private var controlRaised = false
    /// Another app came to the front after SyncPlayer was (not set when it started in the back,
    /// e.g. from the command line or at login, so outputs still cover the menu bar then).
    private var leftFront = false
    /// Info settings before H showed the key list (restored when it is closed).
    private var helpSaved: (Bool, Bool)?
    private var message = ""
    private var messageUntil = 0.0
    private var saveWork: DispatchWorkItem?
    private var tickTimer: Timer?
    private var logTimer: Timer?
    private var keyMonitor: Any?

    /// Every key, in groups: shown in the key list window (Help menu) and, as text, on the outputs with H.
    static var keyGroups: [KeyGroup] { [
        KeyGroup(title: "Playback", keys: [
            KeyItem(key: "space", what: L("再生／停止（マスター）", "Play / stop (master)")),
            KeyItem(key: "R  ↑", what: L("頭へ", "Go to start")),
            KeyItem(key: "↓", what: L("終わりの 3 秒前へ", "3 s before the end")),
            KeyItem(key: "←  →", what: L("1 コマ戻る／進む（止めているとき）", "1 frame back / forward (when stopped)")),
            KeyItem(key: "⇧←  ⇧→", what: L("1 秒戻る／進む", "1 s back / forward")),
            KeyItem(key: "A", what: L("音を出す／消す", "Sound on / off"))]),
        KeyGroup(title: "Windows and Display", keys: [
            KeyItem(key: "S", what: L("操作の窓を出す／隠す", "Show / hide the control window")),
            KeyItem(key: "⌘0", what: L("左の欄を隠す／出す", "Hide / show the left column")),
            KeyItem(key: "⌥⌘0", what: L("右の欄を隠す／出す", "Hide / show the right column")),
            KeyItem(key: "⇧⌘Y", what: L("詳しい状態を隠す／出す", "Hide / show the status panel")),
            KeyItem(key: "⇧⌘M", what: L("Seat Map（全部の Seat と機器）", "Seat Map (every seat and machine)")),
            KeyItem(key: "I", what: L("動作確認の文字", "Info text")),
            KeyItem(key: "N", what: L("Mac 名とディスプレイの番号", "Mac names and display numbers")),
            KeyItem(key: "T", what: L("レイヤー名とファイル名", "Layer and file names")),
            KeyItem(key: "V", what: L("選択ツール（既定）: 左ドラッグで素材を動かす・回す（プレビューだけ）", "Selection tool (default): left drag moves or turns a layer (preview only)")),
            KeyItem(key: "P", what: L("手のひらツール: 左ドラッグでプレビューを動かす（プレビューだけ）", "Hand tool: left drag pans the preview (preview only)")),
            KeyItem(key: "⇧Z", what: L("プレビューを選んだレイヤーに合わせる", "Fit the preview to the selected layer")),
            KeyItem(key: "H  ?", what: L("キー一覧（Screen に）", "Key list (on the screens)")),
            KeyItem(key: "F", what: L("全画面", "Full screen")),
            KeyItem(key: "D", what: L("次のディスプレイへ", "Next display")),
            KeyItem(key: "G", what: L("格子", "Grid")),
            KeyItem(key: "M", what: L("マスター⇔フォロワー", "Master ⇔ follower")),
            KeyItem(key: "Q", what: L("終了", "Quit"))]),
        KeyGroup(title: "Screens and Layers", keys: [
            KeyItem(key: "O", what: L("次の Screen", "Next screen")),
            KeyItem(key: "L", what: L("次のレイヤー", "Next layer")),
            KeyItem(key: "+  −", what: L("大きさ", "Scale")),
            KeyItem(key: "[  ]", what: L("回転", "Rotate")),
            KeyItem(key: "0", what: L("戻す（編集中はその変形、ほかは位置・大きさ・回転）", "Reset (the warp being edited, else the transform)"))]),
        KeyGroup(title: "Editing Warps", keys: [
            KeyItem(key: "E", what: L("変形: 素材の中をドラッグで移動、角の外で回転、角の点で四隅、⇧ または ⌥ +角の点で縦横比を保って全体を拡大縮小（中心から）、⇧ で縦横・15°", "Transform: drag inside to move, outside a corner to rotate, a corner point to pin, ⇧ or ⌥ on a point to scale everything with the aspect kept (about the middle), ⇧ for axis / 15°")),
            KeyItem(key: "W / B", what: L("曲面メッシュ: 点をドラッグ。押した点にハンドルが出て、四角いハンドルをドラッグで曲げる。0 で点とハンドルを戻す", "Mesh: drag points; the picked point shows handles, drag a square one to bend the curve; 0 resets points and handles")),
            KeyItem(key: "Tab", what: L("次の点", "Next point")),
            KeyItem(key: "↑ ↓ ← →", what: L("点を 1 px 動かす（左の一覧を押したあとは ↑ ↓ は一覧の行。プレビューを押すと点に戻る）", "Move the point 1 px (after a click in a left list, ↑ ↓ move its rows; click the preview to move points again)")),
            KeyItem(key: "⇧ + ↑ ↓ ← →", what: L("点を 10 px 動かす", "Move the point 10 px"))]),
        KeyGroup(title: "Show File", keys: [
            KeyItem(key: "⌘O", what: L("展示のファイルを開く", "Open a show")),
            KeyItem(key: "⌘S", what: L("別名で保存", "Save As")),
            KeyItem(key: "⇧⌘E", what: L("素材をまとめる", "Collect Files")),
            KeyItem(key: "⌘Z", what: L("戻す", "Undo")),
            KeyItem(key: "⇧⌘Z", what: L("やり直す", "Redo")),
            KeyItem(key: "↑ ↓", what: L("左の一覧で行を押したあと: 上下の行を選ぶ", "After clicking a row in the left lists: pick the row above / below")),
            KeyItem(key: "delete", what: L("左の一覧で選んだ行を消す・外す（⌘・⇧ クリックで複数）", "Delete the rows picked in the left lists (⌘ / ⇧ click for several)")),
            KeyItem(key: "⌘,", what: L("設定（この Mac の見た目・言語・確かめの窓）", "Settings (this Mac: look, language, confirm windows)"))]),
        KeyGroup(title: "While Typing", keys: [
            KeyItem(key: "esc", what: L("入力を終える（space がまた再生に効く）", "Leave the field (space plays again)")),
            KeyItem(key: "return", what: L("決める", "Set"))]),
    ] }

    static var keyHelp: String {
        keyGroups.map { g in
            "[\(g.title)] " + g.keys.map { "\($0.key) \($0.what)" }.joined(separator: "   ")
        }.joined(separator: "\n")
    }

    init(opts: Options) { self.opts = opts }

    // MARK: start

    func start() {
        buildMenu()
        refreshScreens()
        var s: Show?
        if let f = opts.showFile {
            s = ShowStore.read(URL(fileURLWithPath: f))
            if s == nil { print("cannot read show: \(f)") } else { showFile = absolute(f); fileShow = s }
        }
        let overridden = !opts.files.isEmpty
        if overridden { detachShowFile(forget: false) }
        if s == nil {
            s = ShowStore.loadCurrent()
            // Keep writing to the show file opened last time, if it still holds the same exhibition.
            // Other Macs may have written their seats to it since (a shared file): read it from the
            // file then (this Mac's seat was written there too, on every change).
            // A file from 0.3.3 or older has no id (a new one each read): the same content counts.
            if !overridden, let cur = s, let f = UserDefaults.standard.string(forKey: "showFile"),
               var fs = ShowStore.read(URL(fileURLWithPath: f)) {
                // (Its one seat also gets a new id each read, and its version is older.)
                var same = fs; same.id = cur.id; same.version = cur.version
                if same.seats.count == 1 && cur.seats.count == 1 { same.seats[0].id = cur.seats[0].id }
                if fs.id == cur.id || same.fileContent == cur.fileContent {
                    if fs.id != cur.id { fs = same }
                    // This Mac's seat from its own copy only when the last write to the file failed
                    // (e.g. the shared folder was away); else the file's (another Mac may have adjusted it).
                    let fileAsIs = fs
                    if UserDefaults.standard.bool(forKey: "showFileBehind"), let mine = ShowStore.rememberedSeat(cur) ?? cur.seats.first?.id,
                       let st = cur.seats.first(where: { $0.id == mine }),
                       let i = fs.seats.firstIndex(where: { $0.id == mine }) { fs.seats[i] = st }
                    // fileShow is what the file holds, so a seat taken from the copy is written there.
                    showFile = f; fileShow = fileAsIs; s = fs
                }
            }
        }
        if !opts.files.isEmpty {
            let paths = opts.files.map(absolute)
            if var cur = s, cur.clips.count == paths.count {
                for i in cur.clips.indices { cur.clips[i].path = paths[i] }   // keep the layout, swap the movies
                s = cur
            } else {
                s = Show.make(paths: paths, look: s?.outputs.first?.layers.first?.look ?? DisplaySettings())
            }
        }
        let missing = s.map { !$0.clips.contains(where: { FileManager.default.fileExists(atPath: $0.path) }) } ?? true
        if missing {
            NSApp.activate(ignoringOtherApps: true)
            let n = s?.clips.count ?? 0
            let msg = n > 0 ? L("映像が見つかりません。\(n) 本の映像を選ぶと、今の配置のまま使えます（同じ名前の映像は同じ場所に）", "Clips not found. Choose \(n) clips to keep the current layout (clips with the same name go to the same place)")
                            : L("同期再生する映像を選んでください（複数選べます）", "Choose the clips to play in sync (several allowed)")
            // The very first start: offer the practice movies, so a student can begin without any.
            var practice: Show?
            if n == 0 {
                let a = NSAlert()
                a.messageText = L("SyncPlayer へようこそ", "Welcome to SyncPlayer")
                a.informativeText = L("はじめてなら「練習用の映像で始める」がおすすめです。番号入りの映像 4 本とマスクの見本をこの Mac で作って開きます（数秒）。自分の映像はあとから足せます。", "New here? Try Start with Practice Clips: it makes 4 numbered clips and a sample mask on this Mac and opens them (a few seconds). You can add your own clips later.")
                a.addButton(withTitle: L("練習用の映像で始める", "Start with Practice Clips"))
                a.addButton(withTitle: L("自分の映像を選ぶ…", "Choose My Clips…"))
                if a.runModal() == .alertFirstButtonReturn {
                    practice = Practice.makeShow()
                    if practice == nil { notify(L("練習用の映像を作れませんでした。自分の映像を選んでください", "Couldn't make the practice clips. Please choose your own clips")) }
                }
            }
            let urls = practice != nil ? [] : pickMovies(message: msg, multiple: true)
            if let p = practice {
                detachShowFile(forget: true)
                s = p
            } else
            { guard !urls.isEmpty else {
                print("usage: SyncPlayer [--master|--follower] <movie>... [--show FILE] [--seat NAME] [--audio|--mute] ...")
                exit(1)
            }
            if var cur = s, cur.clips.count == urls.count {
                // Keep the layout: same file names first, then the rest in order.
                var rest = urls
                var assigned = Array(repeating: false, count: cur.clips.count)
                for i in cur.clips.indices {
                    if let k = rest.firstIndex(where: { $0.lastPathComponent == cur.clips[i].name }) {
                        cur.clips[i].path = rest.remove(at: k).path; assigned[i] = true
                    }
                }
                for i in cur.clips.indices where !assigned[i] { cur.clips[i].path = rest.removeFirst().path }
                s = cur
            } else {
                // A different show: keep the old one aside and leave the opened file untouched.
                let prev = ShowStore.base.appendingPathComponent("current.prev.syncshow")
                try? FileManager.default.removeItem(at: prev)
                try? FileManager.default.copyItem(at: ShowStore.currentURL, to: prev)
                detachShowFile(forget: true)
                s = Show.make(paths: urls.map(\.path))
            }
            }
        }
        guard var show0 = s else { exit(1) }
        if opts.preset != nil { print("--preset: presets were removed; a show file holds every seat (--show, --seat)") }
        show0 = chooseSeat(show0, asking: opts.seat == nil && !opts.roleGiven)
        if show0.outputs.isEmpty, let c = show0.clips.first {
            show0.outputs = [OutputConfig(name: L("Screen 1", "Screen 1"), layers: [Layer(clipID: c.id)])]
        }
        if let sc = opts.screen { show0.outputs[0].screen = sc }
        if opts.fullscreen { show0.outputs[0].fullscreen = true }
        // The exhibition master (kept per Mac, not in the show) opens as master and plays.
        let startMaster = opts.roleGiven ? opts.master : exhibitMaster
        audioOn = opts.audio ?? show0.audioOn ?? startMaster

        buildControlWindow()
        watchUse()
        applyTheme()
        show = show0
        selectedOutput = show.outputs.first?.id
        tellOldTransforms(show0)
        setRole(master: startMaster)
        installKeys()
        undoStack.removeAll(); redoStack.removeAll()
        layerViewSort = nil; clipViewSort = nil
        // Exhibition: the master plays by itself a few seconds after opening (followers catch up).
        if !opts.roleGiven && exhibitMaster && opts.autoplay == nil {
            DispatchQueue.main.asyncAfter(deadline: .now() + 3) { [weak self] in
                guard let self, let m = self.master, !m.schedule.playing else { return }
                m.play()
                self.notify(L("開いたので自動で再生しました", "Opened, so playback started automatically"))
            }
        }
        // Another app or a macOS dialog (e.g. the local network permission) in front: full-screen
        // outputs step down so it is not hidden behind them; back up when SyncPlayer is active again.
        NotificationCenter.default.addObserver(forName: NSApplication.didResignActiveNotification,
                                               object: nil, queue: .main) { [weak self] _ in self?.leftFront = true; self?.refreshLevels() }
        NotificationCenter.default.addObserver(forName: NSApplication.didBecomeActiveNotification,
                                               object: nil, queue: .main) { [weak self] _ in
            self?.leftFront = false; self?.refreshLevels()
            // Back from System Settings (the login item may have been approved there).
            let on = SMAppService.mainApp.status == .enabled
            if self?.loginItemOn != on { self?.loginItemOn = on }
        }
        NotificationCenter.default.addObserver(forName: NSApplication.didChangeScreenParametersNotification,
                                               object: nil, queue: .main) { [weak self] _ in self?.screensChanged() }

        tickTimer = Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { [weak self] _ in self?.tick() }
        // The app's file name carries its version, so after an update the login item may still name
        // the old file: enter this one again when Open at Login was on (check 63 M1: also when it was
        // turned on in 0.3.4, which did not remember it).
        if SMAppService.mainApp.status == .enabled { UserDefaults.standard.set(true, forKey: "login.wanted") }
        if UserDefaults.standard.bool(forKey: "login.wanted") {
            try? SMAppService.mainApp.register()
            loginItemOn = SMAppService.mainApp.status == .enabled
        }
        RunLoop.main.add(tickTimer!, forMode: .common)
        if opts.log {
            logTimer = Timer.scheduledTimer(withTimeInterval: opts.logInterval, repeats: true) { [weak self] _ in
                self?.printLog()
            }
        }
        if let a = opts.autoplay {
            DispatchQueue.main.asyncAfter(deadline: .now() + a) { [weak self] in self?.master?.play() }
        }
        if let sw = opts.switchAfter {
            DispatchQueue.main.asyncAfter(deadline: .now() + sw) { [weak self] in self?.toggleRole() }
        }
        if let n = opts.selectClip, n >= 1 {
            // Footage tab with that clip picked (its preview under the list), for tests run without the screen.
            UserDefaults.standard.set(1, forKey: "ui.leftTab")
            if n <= show.clips.count { selectedClip = show.clips[n - 1].id }
        }
        if let q = opts.quitAfter {
            DispatchQueue.main.asyncAfter(deadline: .now() + q) { [weak self] in self?.quitWithoutAsking = true; NSApp.terminate(nil) }
        }
    }

    private func absolute(_ p: String) -> String { URL(fileURLWithPath: p).standardizedFileURL.path }

    private func buildMenu() {
        let main = NSMenu()
        let appItem = NSMenuItem()
        main.addItem(appItem)
        let appMenu = NSMenu()
        appMenu.addItem(MenuAction.item(L("設定…", "Settings…"), key: ",") { [weak self] in self?.showSettingsWindow() })
        appMenu.addItem(.separator())
        appMenu.addItem(withTitle: L("SyncPlayer を終了", "Quit SyncPlayer"), action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        appItem.submenu = appMenu
        let fileItem = NSMenuItem()
        main.addItem(fileItem)
        let file = NSMenu(title: L("ファイル", "File"))
        file.addItem(MenuAction.item(L("開く…", "Open…"), key: "o") { [weak self] in self?.openShow() })
        file.addItem(MenuAction.item(L("別名で保存…", "Save As…"), key: "s") { [weak self] in self?.saveShowAs() })
        file.addItem(.separator())
        let col = MenuAction.item(L("素材をまとめる…", "Collect Files…"), key: "e") { [weak self] in self?.showCollectWindow() }
        col.keyEquivalentModifierMask = [.command, .shift]
        file.addItem(col)
        fileItem.submenu = file
        // Text editing (copy / paste in the name fields).
        let editItem = NSMenuItem()
        main.addItem(editItem)
        let edit = NSMenu(title: L("編集", "Edit"))
        edit.addItem(withTitle: L("取り消す", "Undo"), action: Selector(("undo:")), keyEquivalent: "z")
        edit.addItem(.separator())
        edit.addItem(withTitle: L("カット", "Cut"), action: #selector(NSText.cut(_:)), keyEquivalent: "x")
        edit.addItem(withTitle: L("コピー", "Copy"), action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        edit.addItem(withTitle: L("ペースト", "Paste"), action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        edit.addItem(withTitle: L("すべてを選択", "Select All"), action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")
        editItem.submenu = edit
        // View: hide or show the left and right columns (Akira 2026-11-26), keys like Xcode.
        let viewItem = NSMenuItem()
        main.addItem(viewItem)
        let view = NSMenu(title: L("表示", "View"))
        view.addItem(MenuAction.item(L("左の欄を隠す／出す", "Hide / Show Left Column"), key: "0") { AppModel.toggleUI("ui.hideLeft") })
        let right = MenuAction.item(L("右の欄を隠す／出す", "Hide / Show Right Column"), key: "0") { AppModel.toggleUI("ui.hideRight") }
        right.keyEquivalentModifierMask = [.command, .option]
        view.addItem(right)
        let st = MenuAction.item(L("詳しい状態を隠す／出す", "Hide / Show Status Panel"), key: "y") { AppModel.toggleUI("ui.hideStatus") }
        st.keyEquivalentModifierMask = [.command, .shift]
        view.addItem(st)
        view.addItem(.separator())
        let map = MenuAction.item("Seat Map", key: "m") { [weak self] in self?.showSeatMapWindow() }
        map.keyEquivalentModifierMask = [.command, .shift]
        view.addItem(map)
        viewItem.submenu = view
        let helpItem = NSMenuItem()
        main.addItem(helpItem)
        let help = NSMenu(title: L("ヘルプ", "Help"))
        let keys = MenuAction.item(L("キー一覧", "Keyboard Shortcuts"), key: "/") { [weak self] in self?.showKeyWindow() }
        help.addItem(keys)
        helpItem.submenu = help
        NSApp.helpMenu = help
        NSApp.mainMenu = main
    }

    /// Flip a per-Mac on/off setting the views read with @AppStorage (the side columns).
    static func toggleUI(_ key: String) {
        let d = UserDefaults.standard
        d.set(!d.bool(forKey: key), forKey: key)
    }

    private var seatMapWindow: NSWindow?
    /// A full-screen output covers this frame (by frames, as for the control window).
    private func seatMapCovered(_ f: NSRect) -> Bool { outputs.values.contains { $0.isFull && $0.window.frame.intersects(f) } }
    /// View ▸ Seat Map (⇧⌘M): every seat and the machine in it (Akira 2026-11-28, its own window).
    func showSeatMapWindow() {
        if seatMapWindow == nil {
            let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 720, height: 480),
                             styleMask: [.titled, .closable, .resizable, .miniaturizable], backing: .buffered, defer: false)
            w.title = "Seat Map"
            w.isReleasedWhenClosed = false
            w.setFrameAutosaveName("SeatMap")
            w.contentView = NSHostingView(rootView: SeatMapView(model: self))
            if w.frame.origin == .zero { w.center() }
            seatMapWindow = w
        }
        // Not raised: over a display with a full-screen output it would cover the picture. By frames
        // (a closed window may not report its screen). On a display with a full-screen output it moves
        // to one without; with no such display it is not opened, because a window hidden behind the
        // outputs would still take the keys (regression 14, 98; check 2 N1).
        if let w = seatMapWindow, seatMapCovered(w.frame) {
            let fulls = outputs.values.filter(\.isFull).map { $0.window.frame }
            guard let free = NSScreen.screens.first(where: { sc in !fulls.contains { $0.intersects(sc.frame) } }) else {
                notify(L("Seat Map は全画面の Screen と同じディスプレイには出せない（ほかのディスプレイが無い）。全画面をやめると開ける",
                         "The Seat Map can't open over a full-screen display (no other display). Leave full screen to open it"), seconds: 5)
                return
            }
            w.setFrameOrigin(NSPoint(x: free.visibleFrame.minX + 40, y: free.visibleFrame.maxY - w.frame.height - 40))
        }
        seatMapWindow?.makeKeyAndOrderFront(nil)
    }

    private var keyWindow: NSWindow?
    /// The key list in its own window (Help menu > キー一覧, ⌘/).
    func showKeyWindow() {
        if keyWindow == nil {
            let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 560, height: 640),
                             styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
            w.title = L("キー一覧", "Keyboard Shortcuts")
            w.isReleasedWhenClosed = false
            w.contentView = NSHostingView(rootView: KeyListView())
            w.center()
            keyWindow = w
        }
        raisePanel(keyWindow)
        keyWindow?.makeKeyAndOrderFront(nil)
    }

    // MARK: show changes

    private func showDidChange(_ old: Show) {
        recordUndo(old)
        // One Cut per movie, shown by every layer of the movie (re-assigns once, in the same undo step).
        var rule = show
        if rule.enforceOneCut() { show = rule }
        refreshMeshFits()
        if show.seatClips != old.seatClips { transport.setClips(show.seatClips) }
        // A show opened or another seat brings this Mac's sound setting with it.
        var soundChanged = show.seatClips != old.seatClips || show.audioClip != old.audioClip
            || show.audioVolume != old.audioVolume || show.audioDevice != old.audioDevice
        if show.audioOn != old.audioOn, let a = show.audioOn, a != audioOn, opts.audio == nil { audioOn = a; soundChanged = true }
        if soundChanged { applyAudio() }
        if show.outputs != old.outputs { syncOutputs() }
        fixSelection()
        redrawOverlays()
        scheduleSave()
        scheduleShare()
    }

    private func scheduleSave() {
        saveWork?.cancel()
        let w = DispatchWorkItem { [weak self] in self?.saveNow() }
        saveWork = w
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5, execute: w)
    }

    func saveNow() {
        saveWork?.cancel()
        // A show received from the master is kept in received/, and this Mac's own show files stay as they are.
        if let r = receivedURL { _ = ShowStore.write(show, to: r); return }
        _ = ShowStore.write(show, to: ShowStore.currentURL)
        if let f = showFile, show.fileContent != fileShow?.fileContent {
            backUpOnce(f)
            mergeFromDisk(f)
            let ok = ShowStore.write(show, to: URL(fileURLWithPath: f))
            UserDefaults.standard.set(!ok, forKey: "showFileBehind")
            if ok { fileShow = show }
            else { notify(L("ショーのファイルに書けません: \((f as NSString).lastPathComponent)", "Can't write the show file: \((f as NSString).lastPathComponent)")) }
        }
    }

    /// Several Macs may write one show file (a shared or synced folder). When the file was changed
    /// elsewhere since this Mac read or wrote it, the other seats are taken from it (each Mac
    /// edits its own seat), new seats and clips there are kept, then this Mac's seat is written.
    private func mergeFromDisk(_ f: String) {
        guard let disk = ShowStore.read(URL(fileURLWithPath: f)), let mine = fileShow,
              disk.id == show.id, disk.fileContent != mine.fileContent else { return }
        var m = show
        for d in disk.seats where d.id != show.seatID {
            if let i = m.seats.firstIndex(where: { $0.id == d.id }) {
                // Changed on that Mac (not by this one since): take it.
                if mine.seats.first(where: { $0.id == d.id }) == m.seats[i] { m.seats[i] = d }
            } else if !mine.seats.contains(where: { $0.id == d.id }) {
                m.seats.append(d)          // a seat added elsewhere
            }
        }
        // A seat deleted elsewhere (and not changed here since): delete it here too. Never this Mac's seat.
        m.seats.removeAll { st in
            st.id != show.seatID && !disk.seats.contains(where: { $0.id == st.id })
                && mine.seats.contains(where: { $0.id == st.id }) && mine.seats.first(where: { $0.id == st.id }) == st
        }
        for c in disk.clips where !m.clips.contains(where: { $0.id == c.id }) && !mine.clips.contains(where: { $0.id == c.id }) {
            m.clips.append(c)              // a clip added elsewhere
        }
        // A clip removed elsewhere (unchanged here, and not on this Mac's seat): remove it here too.
        let usedHere = Set(m.seats.flatMap { $0.outputs.flatMap { $0.layers.map(\.clipID) } } + m.seats.compactMap(\.audioClip))
        m.clips.removeAll { c in
            !disk.clips.contains(where: { $0.id == c.id }) && mine.clips.contains(c) && !usedHere.contains(c.id)
        }
        // Loop settings: the file's, unless this Mac changed them since.
        if m.loopTogether == mine.loopTogether { m.loopTogether = disk.loopTogether }
        if m.loopLength == mine.loopLength { m.loopLength = disk.loopLength }
        if m.loopClip == mine.loopClip { m.loopClip = disk.loopClip }
        guard m != show else { return }
        undoing = true; show = m; undoing = false
        // Undo would bring the other seats back to before this (and write that): start undo again here.
        undoStack.removeAll(); redoStack.removeAll()
        notify(L("ほかの Mac の変更（ほかの Seat）を取り込みました", "Took in changes made on another Mac (other seats)"))
    }

    // MARK: seats

    /// Sets this Mac's seat in s: --seat, else the one remembered for this exhibition, else (when
    /// asking and there are several) the seat chooser, else the first.
    func chooseSeat(_ s: Show, asking: Bool) -> Show {
        var s = s
        if let n = opts.seat, let st = s.seats.first(where: { $0.name == n || $0.id == n }) { s.seatID = st.id }
        else if let r = ShowStore.rememberedSeat(s), s.seats.contains(where: { $0.id == r }) { s.seatID = r }
        else if s.seats.count > 1 && asking, let id = runSeatChooser(s) { s.seatID = id; ShowStore.rememberSeat(id, for: s) }
        else { s.seatID = s.seats.first?.id ?? "" }   // not remembered: asked again next time
        if opts.seat != nil, s.seats.count > 1 { ShowStore.rememberSeat(s.seatID, for: s) }
        return s
    }

    /// The seat chooser in its own window, waiting for the answer. nil = cancelled (keeps the first).
    private func runSeatChooser(_ s: Show) -> String? {
        NSApp.activate(ignoringOtherApps: true)
        var picked: String?
        let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 760, height: 360),
                         styleMask: [.titled], backing: .buffered, defer: false)
        w.title = showFile.map { ($0 as NSString).lastPathComponent } ?? "SyncPlayer"
        w.isReleasedWhenClosed = false
        w.contentView = NSHostingView(rootView: SeatChooserView(show: s, current: ShowStore.rememberedSeat(s)) { id in
            picked = id
            NSApp.stopModal()
        })
        w.center()
        panelOpen = true
        NSApp.runModal(for: w)
        panelOpen = false
        w.orderOut(nil)
        return picked
    }

    /// Another Mac (or this master) is the same seat.
    func seatClash(_ name: String?) -> Bool {
        guard let n = name, show.seats.count > 1 else { return false }
        if !isMaster, let all = masterDevices { return all.filter { $0.seat == n }.count > 1 }
        return peers.filter { $0.seat == n }.count + (show.seat.name == n ? 1 : 0) > 1
    }

    /// The master's seat assignments for other machines (name → seat name), sent in every beacon
    /// while this Mac is master. A machine named here switches to that seat (Akira 2026-12-04).
    var seatAssign: [String: String] = [:]
    /// What this follower last applied (so a seat it picked by hand afterwards is not undone every beacon).
    private var lastSeatAssign: String?

    /// Whether this Mac's seat was chosen (given with --seat, or picked and remembered); nil when the show
    /// has one seat. A Mac that only took the first seat as a default says false, so the master can move it.
    var seatIsChosen: Bool? {
        guard show.seats.count > 1 else { return nil }
        if opts.seat != nil { return true }
        return ShowStore.rememberedSeat(show) == show.seatID
    }

    /// Master only: one machine to a seat. A machine that has not chosen a seat (it took the first one as
    /// its default) goes to the first free seat when another machine is already in its seat; a seat chosen
    /// on purpose (a spare placed beside another machine) is never moved (Akira 2026-12-04).
    private func autoSeatPeers(_ ps: [Master.Peer]) {
        guard isMaster, show.seats.count > 1 else { return }
        var taken: [String: Int] = [show.seat.name: 1]
        for p in ps where p.seatChosen != false { if let s = p.seat { taken[s, default: 0] += 1 } }
        let unchosen = ps.filter { $0.seatChosen == false && $0.seat != nil && $0.os != "linux" }.sorted { $0.name < $1.name }
        for p in unchosen {
            guard let s = p.seat else { continue }
            if let a = seatAssign[p.name], show.seats.contains(where: { $0.name == a }) {   // already told: count where it is going
                taken[a, default: 0] += 1; continue
            }
            if taken[s, default: 0] == 0 { taken[s] = 1; continue }
            if let free = show.seats.first(where: { taken[$0.name, default: 0] == 0 }) {
                taken[free.name] = 1
                assignSeat(machine: p.name, seat: free.name, automatic: true)
            } else { taken[s, default: 0] += 1 }   // every seat is taken: it stays
        }
    }

    /// Master only: give another machine a seat. It switches within a second or two.
    func assignSeat(machine: String, seat: String, automatic: Bool = false) {
        guard isMaster else { notify(L("他の機器の Seat を変えられるのはマスターの Mac だけ", "Only the master can change another machine's seat")); return }
        seatAssign[machine] = seat
        notify(automatic ? L("「\(machine)」は Seat を選んでいなかったので、空いている Seat「\(seat)」に入れました", "“\(machine)” had not chosen a seat: put it in the free seat “\(seat)”")
                         : L("「\(machine)」を Seat「\(seat)」にするよう伝えました", "Told “\(machine)” to become seat “\(seat)”"))
    }

    /// Follower: the master named this machine in a beacon.
    func applySeatAssign(_ a: [String: String]) {
        guard !isMaster, let want = a[opts.name], want != lastSeatAssign else { return }
        guard let st = show.seats.first(where: { $0.name == want }) else { return }   // the show has not come yet: next beacon
        lastSeatAssign = want
        if st.id != show.seatID { switchSeat(st.id, ask: false) }
    }

    /// Makes this Mac another seat: its outputs, layers and sound change to that seat's.
    func switchSeat(_ id: String, ask: Bool = true) {
        guard id != show.seatID, let st = show.seats.first(where: { $0.id == id }) else { return }
        if ask && !confirm(L("この Mac を Seat「\(st.name)」にしますか？", "Make this Mac seat “\(st.name)”?"),
                           L("Screen・レイヤー・音がその Seat のものに変わります。いまの Seat「\(show.seat.name)」の設定はファイルに残ります。",
                             "Screens, layers and sound change to that seat's. The current seat “\(show.seat.name)” stays in the file as it is."),
                           ok: L("切り替える", "Switch"), icon: AlertPicture.switching(from: show.seat.name, to: st.name)) { return }
        saveNow()
        var s = show
        s.seatID = id
        ShowStore.rememberSeat(id, for: s)
        applyShow(s)
        selectedOutput = show.outputs.first?.id
        notify(L("この Mac は Seat「\(st.name)」", "This Mac is now seat “\(st.name)”"))
    }

    func addSeat() {
        var s = show
        let n = s.newSeatName()
        s.seats.append(Seat(name: n, outputs: [OutputConfig(name: L("Screen 1", "Screen 1"))]))
        show = s
        notify(L("Seat「\(n)」を足しました。その Seat の Mac で開き、Seat に選んでください", "Added seat “\(n)”. Open the show on that seat's Mac and choose it there"))
    }

    /// A copy of a seat (its outputs and layers), as a start for a similar place.
    func duplicateSeat(_ id: String) {
        guard let st = show.seats.first(where: { $0.id == id }) else { return }
        var s = show
        var c = st
        c.id = UUID().uuidString
        c.name = s.newSeatName()
        for o in c.outputs.indices {
            c.outputs[o].id = UUID().uuidString
            for l in c.outputs[o].layers.indices { c.outputs[o].layers[l].id = UUID().uuidString }
        }
        s.seats.append(c)
        show = s
        notify(L("Seat「\(st.name)」を「\(c.name)」に複製", "Duplicated seat “\(st.name)” as “\(c.name)”"))
    }

    func renameSeat(_ id: String, _ name: String) {
        let n = name.trimmingCharacters(in: .whitespaces)
        guard !n.isEmpty, let i = show.seats.firstIndex(where: { $0.id == id }), show.seats[i].name != n else { return }
        if show.seats.contains(where: { $0.name == n && $0.id != id }) { notify(L("Seat「\(n)」はもうあります", "There is already a seat “\(n)”")); return }
        show.seats[i].name = n
    }

    func deleteSeat(_ id: String) {
        guard show.seats.count > 1, let st = show.seats.first(where: { $0.id == id }) else { return }
        guard confirm(L("Seat「\(st.name)」を消しますか？", "Delete seat “\(st.name)”?"),
                      L("その Seat の Screen とレイヤーがファイルから消えます（⌘Z で戻せます）。映像は消えません。",
                        "Its screens and layers are removed from the file (⌘Z brings them back). Clips are kept."), ok: L("消す", "Delete"), skip: .seat) else { return }
        var s = show
        s.seats.removeAll { $0.id == id }
        if id == show.seatID { s.seatID = s.seats[0].id; ShowStore.rememberSeat(s.seatID, for: s) }
        show = s
        notify(L("Seat「\(st.name)」を消しました", "Deleted seat “\(st.name)”"))
    }

    // MARK: collect files

    private var collectWindow: NSWindow?
    @Published var collecting = false

    /// File > 素材をまとめる (⇧⌘E): the window listing every file, then the copy.
    func showCollectWindow() {
        saveNow()
        if collectWindow == nil {
            let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 760, height: 560),
                             styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
            w.title = L("素材をまとめる", "Collect Files")
            w.isReleasedWhenClosed = false
            w.contentView = NSHostingView(rootView: CollectView(model: self))
            w.center()
            collectWindow = w
        }
        raisePanel(collectWindow)
        collectWindow?.makeKeyAndOrderFront(nil)
    }

    func closeCollectWindow() { collectWindow?.orderOut(nil) }

    /// SyncPlayer ▸ Settings… (⌘,): this Mac's own preferences (look, language, confirm windows).
    func showSettingsWindow() {
        if settingsWindow == nil {
            let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 420, height: 300),
                             styleMask: [.titled, .closable], backing: .buffered, defer: false)
            w.isReleasedWhenClosed = false
            w.contentView = NSHostingView(rootView: SettingsView(model: self))
            w.center()
            settingsWindow = w
        }
        settingsWindow?.title = L("設定（この Mac）", "Settings (this Mac)")
        raisePanel(settingsWindow)
        settingsWindow?.makeKeyAndOrderFront(nil)
    }
    private var settingsWindow: NSWindow?

    /// Point a missing movie or mask at its file (in every seat that uses it).
    func relink(_ item: Collect.Item) {
        let urls = pickMovies(message: L("「\(item.name)」を探す", "Locate “\(item.name)”"), multiple: false,
                              images: item.kind == "mask")
        guard let u = urls.first else { return }
        var s = show
        if item.kind == "movie" {
            for i in s.clips.indices where s.clips[i].path == item.path { s.clips[i].path = u.path }
        } else {
            for k in s.seats.indices { for o in s.seats[k].outputs.indices { for l in s.seats[k].outputs[o].layers.indices
                where s.seats[k].outputs[o].layers[l].mask == item.path { s.seats[k].outputs[o].layers[l].mask = u.path } } }
        }
        show = s
    }

    /// Asks where, then copies in the background. seatOnly: only this Mac's seat.
    func collect(zip: Bool, seatOnly: Bool, reveal: Bool) {
        saveNow()
        let p = NSSavePanel()
        let base = showFile.map { (($0 as NSString).lastPathComponent as NSString).deletingPathExtension } ?? "show"
        p.nameFieldStringValue = seatOnly ? "\(base)-\(show.seat.name)" : base
        p.message = zip ? L("zip の名前と置き場所", "Name and place of the zip")
                        : L("新しいフォルダの名前と置き場所（中に .syncshow・movies・masks を作ります）", "Name and place of a new folder (the .syncshow, movies and masks go inside)")
        if zip { p.allowedContentTypes = [.zip] }
        guard runPanel(p) == .OK, let u = p.url else { return }
        let s = Collect.scoped(show, seat: seatOnly ? show.seatID : nil)
        collecting = true
        notify(L("素材をまとめています…", "Collecting files…"))
        DispatchQueue.global(qos: .userInitiated).async {
            let r = Result { try Collect.run(s, to: u, zip: zip) }
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                self.collecting = false
                switch r {
                case .success(let res):
                    let miss = res.missing.isEmpty ? "" : L("（見つからない \(res.missing.count) 件は report.txt に）", " (\(res.missing.count) not found: see report.txt)")
                    self.notify(L("まとめました: \(res.folder.lastPathComponent)、\(res.copied) 件", "Collected: \(res.folder.lastPathComponent), \(res.copied) files") + miss)
                    self.closeCollectWindow()
                    if reveal { NSWorkspace.shared.activateFileViewerSelecting([res.folder]) }
                case .failure(let e):
                    self.notify(L("まとめられませんでした: ", "Couldn't collect: ") + e.localizedDescription)
                    let a = NSAlert(); a.messageText = L("素材をまとめられませんでした", "Couldn't collect the files")
                    a.informativeText = e.localizedDescription; a.runModal()
                }
            }
        }
    }

    /// Stop writing to the show file. forget: false keeps it remembered for the next start.
    private func detachShowFile(forget: Bool) {
        let keep = UserDefaults.standard.string(forKey: "showFile")
        showFile = nil; fileShow = nil
        if !forget { UserDefaults.standard.set(keep, forKey: "showFile") }
    }

    private var backedUp: Set<String> = []
    /// Before the first change to a show file in this run, keep a copy of it in
    /// ~/Library/Application Support/SyncPlayer/backups/ (one per file name).
    private func backUpOnce(_ f: String) {
        guard !backedUp.contains(f) else { return }
        backedUp.insert(f)
        let dir = ShowStore.base.appendingPathComponent("backups", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let dst = dir.appendingPathComponent((f as NSString).lastPathComponent)
        try? FileManager.default.removeItem(at: dst)
        try? FileManager.default.copyItem(at: URL(fileURLWithPath: f), to: dst)
    }

    private func fixSelection() {
        if selectedOutput == nil || !show.outputs.contains(where: { $0.id == selectedOutput }) {
            selectedOutput = show.outputs.first?.id
        }
        let layers = selectedOutputConfig?.layers ?? []
        if let sel = selectedLayer, !layers.contains(where: { $0.id == sel }) {
            // the selected layer is gone (deleted, other Screen): the front one, unless it was cleared on purpose
            selectedLayer = layerDeselected ? nil : layers.last?.id
        } else if selectedLayer == nil && !layerDeselected {
            selectedLayer = layers.last?.id
        }
        // The mesh may have fewer points now (size changed, show or seat changed).
        if let n = nudgeOverlay?.handleCount, selectedHandle >= n { selectedHandle = 0 }
    }

    var selectedOutputIndex: Int? { show.outputs.firstIndex { $0.id == selectedOutput } }
    var selectedOutputConfig: OutputConfig? { selectedOutputIndex.map { show.outputs[$0] } }
    var selectedLayerIndex: (o: Int, l: Int)? {
        guard let o = selectedOutputIndex, let l = show.outputs[o].layers.firstIndex(where: { $0.id == selectedLayer })
        else { return nil }
        return (o, l)
    }
    var selectedLook: DisplaySettings? { selectedLayerIndex.map { show.outputs[$0.o].layers[$0.l].look } }

    func updateLook(_ s: DisplaySettings) {
        guard let i = selectedLayerIndex, show.outputs[i.o].layers[i.l].look != s else { return }
        show.outputs[i.o].layers[i.l].look = s
        learned("adjusted")
    }

    // MARK: undo (⌘Z / ⇧⌘Z)

    private var undoStack: [Show] = []
    private var redoStack: [Show] = []
    private var undoing = false
    private var lastUndoAt = 0.0

    /// While a number is dragged (Scrub), all its changes are one step however slowly it moves.
    static var undoHold = false
    static var undoHoldUsed = false

    /// Changes in quick succession (a slider dragged, keys held) are one step.
    private func recordUndo(_ old: Show) {
        guard !undoing else { return }
        let now = hostNow()
        // A hold left on (a drag whose end never came) runs out after 10 s still (check 46 L2).
        if AppModel.undoHold && AppModel.undoHoldUsed && now - lastUndoAt > 10 { AppModel.undoHold = false }
        let sameStep = AppModel.undoHold ? AppModel.undoHoldUsed : now - lastUndoAt <= 0.7
        if undoStack.isEmpty || !sameStep {
            undoStack.append(old)
            if undoStack.count > 100 { undoStack.removeFirst() }
        }
        if AppModel.undoHold { AppModel.undoHoldUsed = true }
        lastUndoAt = now
        redoStack.removeAll()
    }

    func undoShow() {
        guard let prev = undoStack.popLast() else { notify(L("これより前には戻せません", "Nothing more to undo")); return }
        redoStack.append(show)
        undoing = true; show = prev; undoing = false
        if show.seats.count > 1 { ShowStore.rememberSeat(show.seatID, for: show) }
        fixSelection()
        lastUndoAt = 0
        notify(L("1 つ前に戻しました（⇧⌘Z でやり直す）", "Undone (⇧⌘Z to redo)"))
    }

    func redoShow() {
        guard let next = redoStack.popLast() else { notify(L("やり直すものがありません", "Nothing to redo")); return }
        undoStack.append(show)
        undoing = true; show = next; undoing = false
        if show.seats.count > 1 { ShowStore.rememberSeat(show.seatID, for: show) }
        fixSelection()
        lastUndoAt = 0
        notify(L("やり直しました", "Redone"))
    }

    // MARK: learning (the steps checklist)

    /// Things a student has done once on this Mac (kept in UserDefaults "learned", a list of names).
    @Published private(set) var learnedSet: Set<String> = Set(UserDefaults.standard.stringArray(forKey: "learned") ?? [])
    func learned(_ name: String) {
        guard !learnedSet.contains(name) else { return }
        learnedSet.insert(name)
        UserDefaults.standard.set(Array(learnedSet), forKey: "learned")
    }
    func forgetLearned() {
        learnedSet = []
        UserDefaults.standard.removeObject(forKey: "learned")
    }

    /// The practice show is open (its movies are the practice movies).
    var isPractice: Bool { show.clips.contains { $0.path.hasPrefix(Practice.dir.path) } }

    func openPractice() {
        // A show not saved to a file would be lost (and ⌘Z cannot bring it back).
        if showFile == nil && !show.clips.isEmpty && !isPractice,
           !confirm(L("いまのショーはまだ保存していません。練習用のショーに替えますか？", "This show isn't saved. Replace it with the practice show?"),
                    L("替えると、いまのショー（映像の並びや調整）は戻せません。残すときは「やめる」を押し、上の「保存…」で保存してから開く。", "The current show (clips and adjustments) can't be brought back. To keep it, press Cancel and save it first."),
                    ok: L("替える", "Replace")) { return }
        notify(L("練習用の映像を用意しています…", "Preparing practice clips…"))
        guard let s = Practice.makeShow() else { notify(L("練習用の映像を作れませんでした", "Couldn't make the practice clips")); return }
        saveNow()
        receivedURL = nil
        if showFile != nil { detachShowFile(forget: false) }
        applyShow(s)
        notify(L("練習用のショーを開きました（4 本の映像、4 本目に丸いマスク）", "Opened the practice show (4 clips, a round mask on the 4th)"))
    }

    /// The manual's page for a part of the window (the "?" buttons).
    static let manualBase = "https://lecture.nakayasu.com/syncplayer/"
    static func openManual(_ anchor: String) {
        if let u = URL(string: AppModel.manualBase + "#" + anchor) { NSWorkspace.shared.open(u) }
    }

    func lookBinding<T>(_ kp: WritableKeyPath<DisplaySettings, T>, _ def: T) -> Binding<T> {
        Binding(get: { self.selectedLook?[keyPath: kp] ?? def },
                set: { v in guard var s = self.selectedLook else { return }; s[keyPath: kp] = v; self.updateLook(s) })
    }

    func layerBinding<T: Equatable>(_ kp: WritableKeyPath<Layer, T>, _ def: T) -> Binding<T> {
        Binding(get: { self.selectedLayerIndex.map { self.show.outputs[$0.o].layers[$0.l][keyPath: kp] } ?? def },
                set: { v in
                    guard let i = self.selectedLayerIndex, self.show.outputs[i.o].layers[i.l][keyPath: kp] != v else { return }
                    self.show.outputs[i.o].layers[i.l][keyPath: kp] = v })
    }

    func outputBinding<T: Equatable>(_ kp: WritableKeyPath<OutputConfig, T>, _ def: T) -> Binding<T> {
        Binding(get: { self.selectedOutputConfig?[keyPath: kp] ?? def },
                set: { v in
                    guard let o = self.selectedOutputIndex, self.show.outputs[o][keyPath: kp] != v else { return }
                    self.show.outputs[o][keyPath: kp] = v })
    }

    func visibleBinding(_ layerID: String) -> Binding<Bool> {
        Binding(get: { self.selectedOutputConfig?.layers.first { $0.id == layerID }?.visible ?? false },
                set: { v in
                    guard let o = self.selectedOutputIndex,
                          let l = self.show.outputs[o].layers.firstIndex(where: { $0.id == layerID }) else { return }
                    self.show.outputs[o].layers[l].visible = v
                    // A hidden layer cannot be the selection (Akira 2026-12-03).
                    if !v && self.selectedLayer == layerID { self.deselectLayers() }
                    else if !v { self.layerPicks.remove(layerID) } })
    }

    // MARK: outputs

    /// The show file each window stands for (the last show in use when none was opened).
    /// Accessibility tools read it as the window's document.
    private func updateRepresented() {
        let u = showFile.map { URL(fileURLWithPath: $0) } ?? ShowStore.currentURL
        control?.representedURL = u
        for w in outputs.values { w.window.representedURL = u }
    }

    private func outputTitle(_ o: OutputConfig) -> String {
        "SyncPlayer \(AppModel.version) — \(o.name) — " + (isMaster ? L("マスター", "Master") : L("フォロワー", "Follower")) + " — \(opts.name)"
    }

    /// One full-screen output per display (Akira 2026-11-26: people do things they did not mean to).
    /// When two are full screen on the same display, the one just made full screen or just moved
    /// there stays, and the other goes back to a window, with a message. ⌘Z undoes it.
    private func resolveFullClash() -> Bool {
        let screens = NSScreen.screens
        // Only outputs whose display is connected now: one set to a display that is not there yet
        // (a projector still waking) must keep its full screen for when it comes (check 51 H1).
        func screenOf(_ o: OutputConfig) -> Int? { screens.indices.contains(o.screen) ? o.screen : nil }
        var groups: [Int: [Int]] = [:]
        for (i, o) in show.outputs.enumerated() where o.fullscreen {
            if let k = screenOf(o) { groups[k, default: []].append(i) }
        }
        var s = show
        var any = false
        for idx in groups.values where idx.count > 1 {
            var dropped: [String] = []
            let fresh = idx.last { i in
                let o = show.outputs[i]
                guard let w = outputs[o.id] else { return true }
                return !w.isFull || w.screenIndex != o.screen
            }
            let keep = fresh ?? idx[0]
            for i in idx where i != keep { s.outputs[i].fullscreen = false; dropped.append(s.outputs[i].name); any = true }
            notify(L("1 つのディスプレイに全画面の Screen は 1 つだけ。「\(show.outputs[keep].name)」を全画面にし、「\(dropped.joined(separator: "」「"))」は窓に戻しました（⌘Z で戻せる）",
                     "Only one screen per display can be full screen. \(show.outputs[keep].name) is full screen; \(dropped.joined(separator: ", ")) went back to a window (⌘Z undoes)"))
        }
        if !any { return false }
        show = s
        return true
    }

    private func syncOutputs() {
        // Two full screens on one display: one goes back to a window first, then the windows are placed.
        // (If the change runs this again, the second run finds nothing to do.)
        _ = resolveFullClash()
        let ids = Set(show.outputs.map(\.id))
        for (id, w) in outputs where !ids.contains(id) { w.close(); outputs[id] = nil }
        var created = false
        var moved = false
        for (i, o) in show.outputs.enumerated() {
            if outputs[o.id] == nil {
                guard let w = OutputWindow(id: o.id) else { print("Metal is not available"); exit(1) }
                configure(w)
                outputs[o.id] = w
                w.window.representedURL = showFile.map { URL(fileURLWithPath: $0) } ?? ShowStore.currentURL
                w.apply(o, index: i, title: outputTitle(o))
                w.window.orderFront(nil)
                created = true
            } else if outputs[o.id]?.apply(o, index: i, title: outputTitle(o)) == true {
                moved = true
            }
        }
        // A display or full screen changed from the control window (Akira 2026-11-26: the output
        // seemed to vanish and Chrome behind came forward). Levels for the new screen at once, and
        // SyncPlayer keeps the front with the control window as the key window where it can be seen.
        if moved && !created {
            refreshLevels()
            NSApp.activate(ignoringOtherApps: true)
            if let c = control, c.isVisible,
               !outputs.values.contains(where: { $0.isFull && $0.window.frame.intersects(c.frame) }) || controlRaised {
                c.makeKeyAndOrderFront(nil)
            } else if let w = show.outputs.compactMap({ outputs[$0.id] }).first(where: { $0.isFull }) {
                w.window.makeKeyAndOrderFront(nil)
            }
        }
        // A new windowed output must not hide the control window (full-screen outputs stay above it anyway).
        // The control window also stays the key window, so activating the app does not bring the
        // output above it and the first S hides it.
        // With a full-screen output on the control window's screen, or with the control window hidden
        // (S), an output takes the keys as before, so S, space and Q keep working.
        if created {
            if let c = control, c.isVisible,
               !outputs.values.contains(where: { $0.isFull && $0.window.frame.intersects(c.frame) }) {
                c.makeKeyAndOrderFront(nil)
                c.makeFirstResponder(nil)      // not into a text field, so the keys are not typed there
            } else if let w = show.outputs.compactMap({ outputs[$0.id] }).first(where: { $0.isFull })
                        ?? show.outputs.first.flatMap({ outputs[$0.id] }) {
                w.window.makeKeyAndOrderFront(nil)
            }
        }
        refreshInfo()
        updatePresentation()
    }

    private func configure(_ w: OutputWindow) {
        let id = w.id
        let r = w.picture.renderer
        r.layers = { [weak self] in self?.show.outputs.first { $0.id == id }?.layers ?? [] }
        r.blend = { [weak self] in self?.show.outputs.first { $0.id == id }?.blend }
        r.frames = { [weak self] clip in self?.transport.frames[clip] }
        r.cutOf = { [weak self] l in self?.show.cut(of: l) }
        setupOverlay(w.picture.overlay, outputID: { id }, viewAspect: { [weak w] in w?.viewAspect ?? 16.0 / 9.0 })
        w.onBecomeKey = { [weak self] in
            if self?.selectedOutput != id { self?.selectedOutput = id }
        }
        w.onMovedToScreen = { [weak self] i in
            guard let self, let k = self.show.outputs.firstIndex(where: { $0.id == id }), self.show.outputs[k].screen != i else { return }
            self.show.outputs[k].screen = i
        }
    }

    /// A mesh point's offset and handles, for copy and paste in the right-click menu.
    private var meshClipboard: (dx: Double, dy: Double, tan: [Double])?

    /// The right-click menu in Mesh mode, after Adobe's point menus: what it does is in each title.
    func makeMeshMenu(point k: Int?) -> NSMenu? {
        guard let s0 = selectedLook else { return nil }
        let menu = NSMenu()
        func add(_ jp: String, _ en: String, enabled: Bool = true, _ run: @escaping () -> Void) {
            let i = MenuAction.item(L(jp, en), key: "", run); i.isEnabled = enabled; menu.addItem(i)
        }
        func edit(_ f: @escaping (inout DisplaySettings) -> Void) { guard var s = self.selectedLook else { return }; f(&s); self.updateLook(s) }
        let n = s0.meshPointCount
        if let k, k < n {
            add("この点を元の位置に戻す", "Reset This Point") { edit { s in
                var m = s.meshOffsets; m[k * 2] = 0; m[k * 2 + 1] = 0; s.mesh = m
                if s.meshTangents != nil { s.meshTan = self.tangentsResettingPoint(s, k) } } }
            add("この点のハンドルを自動に戻す", "Reset This Point's Handles", enabled: s0.meshTangents != nil) { edit { s in s.meshTan = self.tangentsResettingPoint(s, k) } }
            menu.addItem(.separator())
            add("この点をコピー（位置とハンドル）", "Copy Point (position and handles)") {
                guard let s = self.selectedLook else { return }
                let m = s.meshOffsets, T = s.meshTangents ?? Warp.autoTangentArray(s, m)
                self.meshClipboard = (m[k * 2], m[k * 2 + 1], Array(T[(k * 4)..<(k * 4 + 4)]))
            }
            add("コピーした点を貼り付け", "Paste Point", enabled: meshClipboard != nil) { edit { s in
                guard let c = self.meshClipboard else { return }
                var m = s.meshOffsets; m[k * 2] = c.dx; m[k * 2 + 1] = c.dy; s.mesh = m
                var T = s.meshTangents ?? Warp.autoTangentArray(s, m)
                for t in 0..<4 { T[k * 4 + t] = c.tan[t] }
                s.meshTan = T } }
            menu.addItem(.separator())
        }
        add("全部のハンドルを自動に戻す", "Reset All Handles", enabled: s0.meshTangents != nil) { edit { $0.resetMeshTangents() } }
        add("メッシュ全体を元に戻す", "Reset Whole Mesh") { edit { $0.resetMesh() } }
        menu.addItem(.separator())
        let sub = NSMenu()
        for d in 2...8 {
            let i = MenuAction.item("\(d)×\(d)", key: "") { edit { if $0.meshCols != d || $0.meshRows != d { $0.setMeshSize(d) } } }
            i.state = (s0.meshCols == d && s0.meshRows == d) ? .on : .off
            sub.addItem(i)
        }
        let parent = NSMenuItem(title: L("格子の分割数（点が戻る）", "Grid Divisions (resets points)"), action: nil, keyEquivalent: "")
        parent.submenu = sub
        menu.addItem(parent)
        return menu
    }

    /// The handles with point k back to the automatic curve (the others as they are).
    private func tangentsResettingPoint(_ s: DisplaySettings, _ k: Int) -> [Double] {
        let auto = Warp.autoTangentArray(s, s.meshOffsets)
        var T = s.meshTangents ?? auto
        for t in 0..<4 { T[k * 4 + t] = auto[k * 4 + t] }
        return T
    }

    private func setupOverlay(_ ov: EditOverlay, outputID: @escaping () -> String?, viewAspect: @escaping () -> Double, preview: Bool = false) {
        ov.modeOf = { [weak self] in self?.editMode ?? .none }
        ov.selectedOf = { [weak self] in self?.selectedHandle ?? 0 }
        ov.select = { [weak self] k in
            guard let self else { return }
            self.selectedHandle = k
            // Bezier mode keeps showing the handles of the last point picked, not of a handle end.
            if self.editMode == .bezier, k < (self.selectedLook?.meshPointCount ?? 0) { self.bezierAnchor = k }
        }
        ov.anchorOf = { [weak self] in self?.bezierAnchor ?? 0 }
        ov.meshMenu = { [weak self] k in self?.makeMeshMenu(point: k) }
        ov.settings = { [weak self] in
            guard let self, let id = outputID(), id == self.selectedOutput else { return nil }
            return self.selectedLook
        }
        ov.aspects = { [weak self] in
            var video = 16.0 / 9.0
            if let self, let i = self.selectedLayerIndex { video = self.layerAspect(self.show.outputs[i.o].layers[i.l]) }
            return (viewAspect(), video)
        }
        ov.onChange = { [weak self] s in self?.updateLook(s) }
        ov.showLabels = { [weak self] in self?.showLabels ?? false }
        if preview {
            ov.handTool = { [weak self] in self?.handTool ?? false }
            // The selected layer always has its frame and points here, so it can be dragged at once
            // (Akira 2026-12-03; replaces the blue outline). Never on the projectors' windows.
            ov.alwaysTransform = true
        }
        ov.labels = { [weak self] in
            guard let self, let id = outputID(), let o = self.show.outputs.first(where: { $0.id == id }) else { return [] }
            let va = viewAspect()
            return o.layers.compactMap { l in
                guard l.visible, let r = self.layerBox(l, viewAspect: va) else { return nil }
                let file = self.clipName(l.clipID)
                return (l.name ?? file, file, r)
            }
        }
    }

    private func updatePresentation() {
        let first = NSScreen.screens.first
        let coversMain = show.outputs.contains { o in
            o.fullscreen && (NSScreen.screens.indices.contains(o.screen) ? Optional(NSScreen.screens[o.screen]) : NSScreen.main) == first
        }
        NSApp.presentationOptions = coversMain ? [.hideDock, .hideMenuBar] : []
    }

    /// Whether the info text is shown now (on full-screen outputs when there are any).
    var infoShownNow: Bool { outputs.values.contains(where: { $0.isFull }) ? infoOnFull : !infoHidden }

    /// One switch for every output (I key and the control window).
    func setInfoShown(_ on: Bool) {
        infoOnFull = on; infoHidden = !on
        helpSaved = nil
        refreshInfo()
        objectWillChange.send()
    }

    /// Show or hide the info text on each output (full-screen ones follow infoOnFull).
    private func refreshInfo() {
        for w in outputs.values { w.info.isHidden = w.isFull ? !infoOnFull : infoHidden }
        refreshLevels()
    }

    /// Hide the pointer while the front-most window under it is a full-screen output (so it shows
    /// over the control window, open / save panels and other apps' windows), not while editing points.
    private func updateCursor() {
        let p = NSEvent.mouseLocation
        let top = NSWindow.windowNumber(at: p, belowWindowWithWindowNumber: 0)
        let hide = NSApp.isActive && editMode == .none
            && outputs.values.contains { $0.isFull && $0.window.isVisible && $0.window.windowNumber == top }
        if hide != cursorHidden {
            cursorHidden = hide
            if hide { NSCursor.hide() } else { NSCursor.unhide() }
        }
    }

    private func screensChanged() {
        refreshScreens()
        for (i, o) in show.outputs.enumerated() { outputs[o.id]?.replace(o, index: i, title: outputTitle(o)) }
        refreshInfo()
        updatePresentation()
        notify(L("ディスプレイのつながりが変わりました（\(NSScreen.screens.count) 枚）", "Displays changed (\(NSScreen.screens.count) connected)"))
    }

    func refreshScreens() {
        screenNames = NSScreen.screens.enumerated().map { i, s in
            "\(i + 1): \(s.localizedName)  \(Int(s.frame.width))×\(Int(s.frame.height))"
        }
        screenShort = NSScreen.screens.enumerated().map { i, s in
            // English in both languages (Akira 2026-11-26), so it also follows a language change.
            "Display \(i + 1) (\(Int(s.frame.width))×\(Int(s.frame.height)))"
        }
    }

    func redrawOverlays() {
        for w in outputs.values { w.picture.overlay.needsDisplay = true }
        preview?.overlay.needsDisplay = true
    }

    func addOutput() {
        let used = Set(show.outputs.map(\.screen))
        let screen = (0..<NSScreen.screens.count).first { !used.contains($0) } ?? 0
        var o = OutputConfig(name: L("Screen \(show.outputs.count + 1)", "Screen \(show.outputs.count + 1)"), screen: screen)
        if let c = show.clips.first { o.layers = [Layer(clipID: c.id)] }
        show.outputs.append(o)
        selectedOutput = o.id
        notify(L("Screen「\(o.name)」を足しました（Display \(screen + 1)）", "Added screen “\(o.name)” (display \(screen + 1))"))
    }

    func removeOutput() {
        guard show.outputs.count > 1, let o = selectedOutputIndex else { notify(L("Screen は 1 つ以上要ります", "At least one screen is needed")); return }
        let name = show.outputs[o].name, oid = show.outputs[o].id
        guard confirm(L("Screen「\(name)」を消しますか？", "Delete screen “\(name)”?"), L("この Screen のレイヤーと、その調整（四隅・メッシュなど）も消えます（⌘Z で戻せます）。", "Its layers and their adjustments (corners, mesh…) are deleted too (⌘Z brings them back)."), ok: L("消す", "Delete"), skip: .output),
              show.outputs.count > 1, let o2 = show.outputs.firstIndex(where: { $0.id == oid }) else { return }
        show.outputs.remove(at: o2)
        notify(L("Screen「\(name)」を消しました", "Deleted screen “\(name)”"))
    }

    func selectNextOutput() {
        guard !show.outputs.isEmpty else { return }
        let i = ((selectedOutputIndex ?? -1) + 1) % show.outputs.count
        selectedOutput = show.outputs[i].id
        notify(L("Screen: \(show.outputs[i].name)", "Screen: \(show.outputs[i].name)"))
    }

    func toggleFullscreen() {
        guard let o = selectedOutputIndex else { return }
        show.outputs[o].fullscreen.toggle()
        outputs[show.outputs[o].id]?.window.makeKeyAndOrderFront(nil)
    }

    func moveToNextScreen() {
        guard let o = selectedOutputIndex else { return }
        let n = max(1, NSScreen.screens.count)
        show.outputs[o].screen = (show.outputs[o].screen + 1) % n
        notify(L("\(show.outputs[o].name) を Display \(show.outputs[o].screen + 1) へ", "\(show.outputs[o].name) to display \(show.outputs[o].screen + 1)"))
    }

    // MARK: layers

    func addLayer() {
        guard let o = selectedOutputIndex, let c = show.clips.first else { return }
        let l = Layer(clipID: c.id)
        show.outputs[o].layers.append(l)
        selectedLayer = l.id
    }

    /// Deletes the picked layers (or the selected one), asking first.
    func removeLayer() {
        guard let o = selectedOutputIndex else { return }
        let oid = show.outputs[o].id
        let ids = layerPicks.isEmpty ? Set([selectedLayer].compactMap { $0 }) : layerPicks
        let gone = show.outputs[o].layers.filter { ids.contains($0.id) }
        guard !gone.isEmpty else { return }
        let title = gone.count == 1
            ? L("レイヤー「\(gone[0].name ?? clipName(gone[0].clipID))」を消しますか？", "Delete layer “\(gone[0].name ?? clipName(gone[0].clipID))”?")
            : L("レイヤー \(gone.count) つを消しますか？", "Delete \(gone.count) layers?")
        guard confirm(title, L("調整（位置・四隅・メッシュ・マスクなど）も消えます（⌘Z で戻せます）。映像のファイルは消えません。", "Their adjustments (transform, corners, mesh, mask…) go too (⌘Z brings them back). Movie files are kept."), ok: L("消す", "Delete"), skip: .layer),
              let o2 = show.outputs.firstIndex(where: { $0.id == oid }) else { return }
        show.outputs[o2].layers.removeAll { ids.contains($0.id) }
        layerPicks = []
        // The loop followed this layer's clip and no layer shows it any more: stop following, keep
        // the length as a typed one (nothing of the setting is left behind in the show).
        if let lc = show.loopClip, gone.contains(where: { $0.clipID == lc }),
           !show.seats.contains(where: { $0.outputs.contains { $0.layers.contains { $0.clipID == lc } } }) {
            var s = show; s.loopClip = nil; show = s
        }
    }

    /// A copy of the selected layer just in front of it (like ⌘D in After Effects).
    func duplicateLayer() {
        guard let i = selectedLayerIndex else { return }
        var l = show.outputs[i.o].layers[i.l]
        l.id = UUID().uuidString
        var s = show
        // One Cut per movie: a layer with a Cut gets its own copy of the movie's entry with its own copy
        // of the Cut, so the copy's Cut can be edited on its own (Akira 2026-12-04).
        if l.cutID != nil, let c = s.cloneClipWithCut(l.clipID) {
            l.clipID = c
            l.cutID = s.clip(c)?.cuts.first?.id
        }
        s.outputs[i.o].layers.insert(l, at: i.l + 1)
        show = s
        selectedLayer = l.id
        layerPicks = []
    }

    /// A click on a list row, like Finder: a plain click picks one row, ⌘ adds or takes away a
    /// row, ⇧ picks the rows between the last clicked and this one. `order` is the list's order.
    /// One click reaches here from the row and from its name; the second call is ignored.
    func clickLayerRow(_ id: String, order: [String]) {
        guard let r = Self.click(id, focus: selectedLayer, picks: layerPicks, order: order, last: &lastRowClick) else { return }
        rowClicking = true; defer { rowClicking = false }
        selectedLayerFolder = nil
        selectedLayer = r.focus; layerPicks = r.picks
    }
    /// The Layers folder row picked by a click (nil = none). A layer click or selection drops it.
    @Published var selectedLayerFolder: String?
    func clickLayerFolderRow(_ id: String) {
        deselectLayers()
        selectedLayerFolder = id
        deleteTarget = { [weak self] in self?.deleteLayerFolder(id); self?.selectedLayerFolder = nil }   // layers stay
        arrowTarget = nil
    }
    func clickClipRow(_ id: String) {
        guard let r = Self.click(id, focus: selectedClip, picks: clipPicks, order: clipsInListOrder.map(\.id), last: &lastRowClick) else { return }
        selectedClip = r.focus; clipPicks = r.picks
    }
    private static func click(_ id: String, focus: String?, picks: Set<String>, order: [String],
                              last: inout TimeInterval) -> (focus: String?, picks: Set<String>)? {
        let stamp = NSApp.currentEvent?.timestamp ?? -1
        if stamp >= 0 && stamp == last { return nil }
        last = stamp
        let m = NSEvent.modifierFlags
        if m.contains(.command) {
            var p = picks.isEmpty ? Set([focus].compactMap { $0 }) : picks
            if p.contains(id) { p.remove(id) } else { p.insert(id) }
            var f = focus
            if p.contains(id) { f = id } else if f == nil || !p.contains(f!) { f = order.first { p.contains($0) } ?? id }
            return (f, p.count > 1 ? p : [])
        }
        if m.contains(.shift), let f = focus, let a = order.firstIndex(of: f), let b = order.firstIndex(of: id) {
            let r = Set(order[min(a, b)...max(a, b)])
            return (f, r.count > 1 ? r : [])
        }
        return (id, [])
    }
    private var lastRowClick: TimeInterval = -2

    /// Move the selected layer toward the front (+1) or back (-1).
    func moveLayer(_ d: Int) {
        guard let i = selectedLayerIndex else { return }
        var layers = show.outputs[i.o].layers
        let me = layers[i.l]
        var j = i.l + d
        guard layers.indices.contains(j) else { return }
        // A folder's layers stay together in the stack. A layer at the edge of its own folder cannot
        // step out of it by the arrows (right-click "Take Out of Folder"); a layer next to another
        // folder's block jumps over the whole block, not into its middle.
        if let mine = me.folder, layers[j].folder != mine {
            notify(L("フォルダの端です。出すには右クリックの「フォルダから出す」", "At the edge of its folder. Use right-click “Take Out of Folder” to leave it"))
            return
        }
        if let other = layers[j].folder, other != me.folder {
            while layers.indices.contains(j + d), layers[j + d].folder == other { j += d }
        }
        layers.remove(at: i.l)
        layers.insert(me, at: j)
        show.outputs[i.o].layers = layers
    }

    /// Drag in the layer list. The list shows the layers front first (reversed), so the offsets
    /// are in that order.
    func moveLayers(fromDisplayed src: IndexSet, toDisplayed dst: Int) {
        guard let o = selectedOutputConfig.flatMap({ c in show.outputs.firstIndex { $0.id == c.id } }) else { return }
        var shown = Array(show.outputs[o].layers.reversed())
        shown.move(fromOffsets: src, toOffset: dst)
        let layers = Array(shown.reversed())
        if layers.map(\.id) != show.outputs[o].layers.map(\.id) { show.outputs[o].layers = layers }
    }

    /// The Layers row being dragged (set when the grip is grabbed, cleared on drop).
    @Published var draggingLayer: String?

    /// Drop of a dragged Layers row: it goes above (below = false) or below the row it was dropped
    /// on, in the shown order (front first).
    func moveLayer(_ id: String, toRowOf target: String, below: Bool) {
        let shown = Array((selectedOutputConfig?.layers ?? []).reversed()).map(\.id)
        guard let s = shown.firstIndex(of: id), let t = shown.firstIndex(of: target) else { DnDLog.w("moveLayer: id or target not found shown=\(shown) id=\(id) target=\(target)"); return }
        DnDLog.w("moveLayer from=\(s) to=\(below ? t + 1 : t) shown=\(shown)")
        moveLayers(fromDisplayed: IndexSet(integer: s), toDisplayed: below ? t + 1 : t)
        // Dropped among a folder's layers: it joins that folder; dropped elsewhere it is out of folders.
        let tf = selectedOutputConfig?.layers.first { $0.id == target }?.folder
        moveLayers([id], toFolder: tf)
    }

    /// A dragged folder: all its layers move together to above (or below) the row dropped on. Dropped
    /// on a layer of another folder it goes above / below that whole folder (never inside it).
    func moveFolder(_ fid: String, toRowOf target: String, below: Bool) {
        guard let c = selectedOutputConfig else { return }
        let shown = Array(c.layers.reversed())
        guard let t = shown.first(where: { $0.id == target }) else { return }
        if t.folder == fid { return }
        var block = shown.filter { $0.folder == fid }
        guard !block.isEmpty else { return }
        var rest = shown.filter { $0.folder != fid }
        var at: Int
        if let tf = t.folder {
            let idx = rest.indices.filter { rest[$0].folder == tf }
            at = below ? (idx.last ?? 0) + 1 : (idx.first ?? 0)
        } else {
            let i = rest.firstIndex { $0.id == target } ?? 0
            at = below ? i + 1 : i
        }
        at = min(max(at, 0), rest.count)
        rest.insert(contentsOf: block, at: at)
        block = []
        guard let o = selectedOutputIndex else { return }
        let layers = Array(rest.reversed())
        if layers.map(\.id) != show.outputs[o].layers.map(\.id) { show.outputs[o].layers = layers }
    }

    /// number = Layers' # column (only for the view: ascending is the list's own order, kept as nil).
    enum SortKey { case number, layerName, fileName, length }

    /// How a list is shown after a column header was pressed (Akira 2026-11-30: sorting to find
    /// a name or a short / long movie must not change what is in front). Only what the list shows:
    /// the show, and so the front and back, stay as they are. nil = the show's own order. Not
    /// saved.
    struct ListSort: Equatable { var key: SortKey; var ascending: Bool }
    @Published var layerViewSort: ListSort? = nil
    @Published var clipViewSort: ListSort? = nil

    /// A header press: ascending, then descending, then back to the list's own order.
    static func nextSort(_ now: ListSort?, _ key: SortKey) -> ListSort? {
        guard let now, now.key == key else { return ListSort(key: key, ascending: true) }
        return now.ascending ? ListSort(key: key, ascending: false) : nil
    }

    private func sortedForView<T>(_ xs: [T], _ sort: ListSort?, length: @escaping (T) -> Double, name: @escaping (T) -> String) -> [T] {
        guard let sort else { return xs }
        if sort.key == .number { return sort.ascending ? xs : xs.reversed() }
        let up: (T, T) -> Bool = { a, b in
            if sort.key == .length {
                let x = length(a), y = length(b)
                if x != y { return x < y }
            }
            return name(a).localizedStandardCompare(name(b)) == .orderedAscending
        }
        return xs.sorted { sort.ascending ? up($0, $1) : up($1, $0) }
    }

    /// The selected Screen's layers in the order the list shows them (front first unless a column
    /// header sorts the view). Clicks, ↑ ↓ and ⇧ picks follow this.
    var layersInListOrder: [Layer] {
        sortedForView(Array((selectedOutputConfig?.layers ?? []).reversed()), layerViewSort,
                      length: { self.clipLength($0.clipID) }, name: { $0.name ?? self.clipName($0.clipID) })
    }

    /// Layers as shown: a folder row where its frontmost layer is (its layers follow when it is open);
    /// folders without layers come first.
    var layerRows: [LayerRow] {
        guard let cfg = selectedOutputConfig else { return [] }
        let shown = layersInListOrder
        var rows: [LayerRow] = []
        for f in cfg.layerFolders where !shown.contains(where: { $0.folder == f.id }) { rows.append(.folder(f, count: 0, allHidden: false)) }
        var seen = Set<String>()
        for l in shown {
            guard let fid = l.folder, let f = cfg.layerFolders.first(where: { $0.id == fid }) else { rows.append(.layer(l, inFolder: false)); continue }
            guard seen.insert(fid).inserted else { continue }
            let members = shown.filter { $0.folder == fid }
            rows.append(.folder(f, count: members.count, allHidden: members.allSatisfy { !$0.visible }))
            if f.open { rows += members.map { .layer($0, inFolder: true) } }
        }
        return rows
    }

    private func editLayerFolders(_ f: (inout OutputConfig) -> Void) {
        guard let o = selectedOutputIndex else { return }
        var cfg = show.outputs[o]
        f(&cfg)
        cfg.regroupLayers()
        if cfg != show.outputs[o] { show.outputs[o] = cfg }
    }
    /// A new Layers folder; the picked layers (if any) go into it. Returns its id (to type its name).
    @discardableResult func newLayerFolder(with ids: Set<String> = []) -> String {
        let f = Folder(name: L("新しいフォルダ", "New Folder"))
        editLayerFolders { c in
            c.layerFolders.append(f)
            for i in c.layers.indices where ids.contains(c.layers[i].id) { c.layers[i].folder = f.id }
        }
        return f.id
    }
    func renameLayerFolder(_ id: String, _ name: String) {
        let n = name.trimmingCharacters(in: .whitespaces)
        guard !n.isEmpty else { return }
        editLayerFolders { c in if let i = c.layerFolders.firstIndex(where: { $0.id == id }) { c.layerFolders[i].name = n } }
    }
    func toggleLayerFolder(_ id: String) {
        editLayerFolders { c in if let i = c.layerFolders.firstIndex(where: { $0.id == id }) { c.layerFolders[i].open.toggle() } }
    }
    /// Deletes the folder; its layers stay where they are, out of any folder.
    func deleteLayerFolder(_ id: String) {
        editLayerFolders { c in
            for i in c.layers.indices where c.layers[i].folder == id { c.layers[i].folder = nil }
            c.layerFolders.removeAll { $0.id == id }
        }
    }
    /// The folder's eye: shows all its layers (when all are hidden) or hides them all.
    func toggleLayerFolderVisible(_ id: String) {
        guard let c = selectedOutputConfig else { return }
        let on = c.layers.filter { $0.folder == id }.allSatisfy { !$0.visible }
        editLayerFolders { c in for i in c.layers.indices where c.layers[i].folder == id { c.layers[i].visible = on } }
        if !on, let sel = selectedLayer, selectedOutputConfig?.layers.first(where: { $0.id == sel })?.folder == id { deselectLayers() }
    }
    /// Puts layers into a folder (nil = out of any folder).
    func moveLayers(_ ids: Set<String>, toFolder f: String?) {
        guard f == nil || (selectedOutputConfig?.layerFolders.contains { $0.id == f } ?? false) else { return }
        editLayerFolders { c in for i in c.layers.indices where ids.contains(c.layers[i].id) { c.layers[i].folder = f } }
    }

    /// Footage as shown: each folder (with its movies when open), then the movies in no folder. Sorting
    /// applies inside each folder and outside them.
    var footageRows: [FootageRow] {
        let sorted = clipsInListOrder
        var rows: [FootageRow] = []
        for f in show.footageFolders {
            let items = sorted.filter { $0.folder == f.id }
            rows.append(.folder(f, items.count))
            if f.open { rows += items.map { .clip($0, inFolder: true) } }
        }
        rows += sorted.filter { $0.folder == nil }.map { .clip($0, inFolder: false) }
        return rows
    }

    /// A new Footage folder; the picked movies (if any) go into it. Returns its id (to type its name).
    @discardableResult func newFootageFolder(with ids: Set<String> = []) -> String {
        var s = show
        let f = Folder(name: L("新しいフォルダ", "New Folder"))
        s.footageFolders.append(f)
        for i in s.clips.indices where ids.contains(s.clips[i].id) { s.clips[i].folder = f.id }
        show = s
        return f.id
    }
    func renameFootageFolder(_ id: String, _ name: String) {
        guard let i = show.footageFolders.firstIndex(where: { $0.id == id }) else { return }
        let n = name.trimmingCharacters(in: .whitespaces)
        if !n.isEmpty && show.footageFolders[i].name != n { show.footageFolders[i].name = n }
    }
    func toggleFootageFolder(_ id: String) {
        guard let i = show.footageFolders.firstIndex(where: { $0.id == id }) else { return }
        show.footageFolders[i].open.toggle()
    }
    /// Deletes the folder; its movies go out to the list (they are not removed from the show).
    func deleteFootageFolder(_ id: String) {
        var s = show
        for i in s.clips.indices where s.clips[i].folder == id { s.clips[i].folder = nil }
        s.footageFolders.removeAll { $0.id == id }
        show = s
    }
    /// Puts movies into a folder (nil = out of any folder).
    func moveClips(_ ids: Set<String>, toFolder f: String?) {
        guard f == nil || show.footageFolders.contains(where: { $0.id == f }) else { return }
        var s = show
        for i in s.clips.indices where ids.contains(s.clips[i].id) && s.clips[i].folder != f { s.clips[i].folder = f }
        if s != show { show = s }
    }

    /// The same for Footage.
    var clipsInListOrder: [Clip] {
        sortedForView(show.clips, clipViewSort, length: { self.clipLength($0.id) }, name: { $0.name })
    }

    /// Loops every Mac together at this clip's length, and keeps following it (a replaced movie
    /// with another length moves the loop too). nil goes back to the longest clip
    /// (Akira 2026-11-26: "ループ時間を特定のレイヤーかフッテージに合わせられるように").
    func loopToClip(_ id: String?) {
        var s = show
        s.loopTogether = true
        s.loopClip = id
        if let id {
            let t = clipLength(id)
            if t > 0 { s.loopLength = max(t, Show.minLoop) }
        } else {
            s.loopLength = 0
        }
        if s != show { show = s }
        notify(id == nil ? L("ループの長さ: いちばん長い映像に合わせる", "Loop length: the longest clip")
                         : L("ループの長さ: 「\(clipName(id!))」に合わせる", "Loop length: follows “\(clipName(id!))”"))
    }

    /// Turns "the loop follows this clip" on or off from a menu. Off keeps the current length as a
    /// typed one.
    func toggleLoopToClip(_ id: String) {
        if show.loopClip == id {
            var s = show; s.loopClip = nil; show = s
            notify(L("ループの長さ: この映像に合わせるのをやめた（今の長さのまま）", "Loop length: no longer follows this clip (length kept)"))
        } else { loopToClip(id) }
    }

    /// Keeps loopLength equal to the followed clip's length once that is known.
    func followLoopClip() {
        guard isMaster, let id = show.loopClip else { return }   // the master's loop is the one used
        // Kept out of undo: ⌘Z of a replace brings the old movie back, and this follows it again
        // (check 67 L1). Never turns Loop Together back on (check 67 M1).
        guard show.clip(id) != nil else { undoing = true; show.loopClip = nil; undoing = false; return }
        let t = clipLength(id)
        guard t > 0 else { return }
        let want = max(t, Show.minLoop)
        if abs(show.loopLength - want) > 0.0005 { undoing = true; show.loopLength = want; undoing = false }
    }

    /// The clip's length in seconds (0 while it is still being read or cannot be opened).
    func clipLength(_ id: String) -> Double { clipInfo(id)?.seconds ?? 0 }

    func selectNextLayer() {
        guard let o = selectedOutputConfig, !o.layers.isEmpty else { return }
        let ids = layersInListOrder.map(\.id)
        let k = ids.firstIndex(where: { $0 == selectedLayer }) ?? -1
        selectedLayer = ids[(k + 1) % ids.count]
        if let c = selectedLayerIndex.flatMap({ show.clip(show.outputs[$0.o].layers[$0.l].clipID) }) { notify(L("レイヤー: \(c.name)", "Layer: \(c.name)")) }
    }

    func arrangeGrid() {
        guard let o = selectedOutputIndex else { return }
        show.arrangeGrid(output: o)
        notify(L("レイヤーを格子に並べました", "Layers tiled in a grid"))
    }

    // MARK: clips

    private func pickMovies(message: String, multiple: Bool, images: Bool = false) -> [URL] {
        let p = NSOpenPanel()
        p.message = message
        p.allowedContentTypes = images ? [.image] : [.movie, .video, .quickTimeMovie, .mpeg4Movie]
        p.allowsMultipleSelection = multiple
        return runPanel(p) == .OK ? p.urls : []
    }

    /// Add movies; each also gets a layer on the selected output.
    func addClips() {
        let urls = pickMovies(message: L("足す映像を選んでください（複数選べます）", "Choose clips to add (several allowed)"), multiple: true)
        guard !urls.isEmpty else { return }
        var s = show
        for u in urls {
            let c = Clip(id: s.newClipID(), path: u.path)
            s.clips.append(c)
            if let o = selectedOutputIndex { s.outputs[o].layers.append(Layer(clipID: c.id)) }
        }
        show = s
        learned("added")
        notify(L("映像を \(urls.count) つ足しました", "Added \(urls.count) clip(s)"))
    }

    /// Show a different movie on one layer (from the layer list's movie chooser or a drop).
    func setLayerClip(_ layerID: String, _ clipID: String) {
        guard show.clip(clipID) != nil else { return }
        // The layer keeps its Cut: it is copied onto the new movie (Akira 2026-12-04).
        var s = show
        guard s.replaceLayerClip(layerID, with: clipID), s != show else { return }
        show = s
        notify(L("レイヤーの映像: \(clipName(clipID))", "Layer clip: \(clipName(clipID))"))
    }

    /// Add movies from files and show the first one on a layer.
    func addClipsForLayer(_ layerID: String) {
        let urls = pickMovies(message: L("このレイヤーに出す映像を選んでください", "Choose the clip for this layer"), multiple: false)
        guard let u = urls.first else { return }
        let c = Clip(id: show.newClipID(), path: u.path)
        var s = show
        s.clips.append(c)
        s.replaceLayerClip(layerID, with: c.id)
        show = s
        learned("added")
        notify(L("映像: \(u.lastPathComponent)", "Clip: \(u.lastPathComponent)"))
    }

    func replaceClip(_ id: String) {
        guard let i = show.clips.firstIndex(where: { $0.id == id }),
              let u = pickMovies(message: L("「\(show.clips[i].name)」と入れ替える映像", "Movie to replace “\(show.clips[i].name)”"), multiple: false).first else { return }
        show.clips[i].path = u.path
        if show.loopClip == id { followLoopClip() }
        learned("added")
        notify(L("映像: \(u.lastPathComponent)", "Clip: \(u.lastPathComponent)"))
    }

    func removeClip(_ id: String) { removeClips([id]) }

    /// Removes the picked clips (or the selected one) from the show.
    func removeSelectedClips() {
        removeClips(clipPicks.isEmpty ? Set([selectedClip].compactMap { $0 }) : clipPicks)
    }

    func removeClips(_ given: Set<String>) {
        let ids = given.filter { id in show.clips.contains { $0.id == id } }
        guard !ids.isEmpty else { return }
        guard show.clips.count > ids.count else { notify(L("映像は 1 つ以上要ります", "At least one clip is needed")); return }
        let users = show.seats.flatMap(\.outputs).reduce(0) { $0 + $1.layers.filter { ids.contains($0.clipID) }.count }
        // Where they are used: seat, output and layer number (1 = front), so it is clear what goes.
        var places: [String] = []
        for st in show.seats {
            for o in st.outputs {
                for (k, l) in o.layers.reversed().enumerated() where ids.contains(l.clipID) {
                    let seat = show.seats.count > 1 ? L("Seat \(st.name)・", "Seat \(st.name) · ") : ""
                    let name = l.name.map { "（\($0)）" } ?? ""
                    places.append("・" + seat + "\(o.name)・" + L("レイヤー \(k + 1)", "Layer \(k + 1)") + name + (ids.count > 1 ? " — " + clipName(l.clipID) : ""))
                }
            }
        }
        let shown = places.prefix(12).joined(separator: "\n") + (places.count > 12 ? L("\n…ほか \(places.count - 12) つ", "\n…and \(places.count - 12) more") : "")
        let title = ids.count == 1
            ? L("映像「\(clipName(ids.first!))」をショーから外しますか？", "Remove clip “\(clipName(ids.first!))” from the show?")
            : L("映像 \(ids.count) 本をショーから外しますか？", "Remove \(ids.count) clips from the show?")
        guard confirm(title,
                      users > 0 ? L("使っているレイヤー \(users) つも、その調整（位置・四隅・メッシュ・マスクなど）ごと消えます（⌘Z で戻せます）。映像のファイルは消えません。\n\n使っている所:\n\(shown)", "\(users) layer(s) using them go too, with their adjustments (⌘Z brings them back). Movie files are kept.\n\nUsed in:\n\(shown)")
                                : L("どのレイヤーでも使っていません。映像のファイルは消えません。", "Not used by any layer. Movie files are kept."), ok: L("外す", "Remove"), skip: .clip) else { return }
        var s = show
        s.clips.removeAll { ids.contains($0.id) }
        // Every seat: its layers that show the clips go too.
        for k in s.seats.indices {
            for o in s.seats[k].outputs.indices { s.seats[k].outputs[o].layers.removeAll { ids.contains($0.clipID) } }
            if let a = s.seats[k].audioClip, ids.contains(a) { s.seats[k].audioClip = nil }
        }
        // The loop followed a removed clip: keep its length as a typed one.
        if let l = s.loopClip, ids.contains(l) { s.loopClip = nil }
        show = s
        clipPicks = []
        if let c = selectedClip, ids.contains(c) { selectedClip = nil }
    }

    /// What the footage library shows for the selected clip (like the top of After Effects' Project
    /// panel): size, frame rate, length, codec, sound, file size. Read once per file, in the background.
    struct ClipInfo: Equatable {
        var width = 0, height = 0
        var fps = 0.0, seconds = 0.0
        var codec = "", audio = false, bytes: Int64 = 0
        /// One property a line, name and value (Akira 2026-11-26: "改行してわかりやすく").
        var rows: [(String, String)] {
            if width == 0 && seconds == 0 { return [(L("状態", "Status"), L("読めない（形式かファイルを確かめる）", "Can't read (check the format or file)"))] }
            var p: [(String, String)] = []
            if width > 0 { p.append((L("大きさ", "Size"), "\(width) × \(height)")) }
            // 29.97 and 23.976 as they are (not rounded to 30 / 24, check 43).
            if fps > 0 {
                var f = String(format: "%.3f", fps)
                while f.hasSuffix("0") { f.removeLast() }
                if f.hasSuffix(".") { f.removeLast() }
                p.append((L("コマ数", "Frame Rate"), f + " fps"))
            }
            if seconds > 0 { p.append((L("長さ", "Duration"), timeString(seconds))) }
            if !codec.isEmpty { p.append((L("形式", "Codec"), codec)) }
            p.append((L("音", "Audio"), audio ? L("あり", "Yes") : L("なし", "No")))
            if bytes > 0 { p.append((L("ファイルの大きさ", "File Size"), ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file))) }
            return p
        }
    }
    @Published private(set) var clipInfos: [String: ClipInfo] = [:]
    private var clipInfoLoading = Set<String>()

    func clipInfo(_ id: String) -> ClipInfo? {
        guard let c = show.clip(id) else { return nil }
        if let i = clipInfos[c.path] { return i }
        let path = c.path
        if clipInfoLoading.insert(path).inserted {
            Task { @MainActor in
                var i = ClipInfo()
                let asset = AVURLAsset(url: URL(fileURLWithPath: path))
                if let v = try? await asset.loadTracks(withMediaType: .video).first {
                    if let sz = try? await v.load(.naturalSize) { i.width = Int(sz.width); i.height = Int(sz.height) }
                    i.fps = Double((try? await v.load(.nominalFrameRate)) ?? 0)
                    if let f = (try? await v.load(.formatDescriptions))?.first {
                        i.codec = Self.codecName(CMFormatDescriptionGetMediaSubType(f))
                    }
                }
                i.audio = !((try? await asset.loadTracks(withMediaType: .audio)) ?? []).isEmpty
                i.seconds = (try? await asset.load(.duration))?.seconds ?? 0
                i.bytes = ((try? FileManager.default.attributesOfItem(atPath: path))?[.size] as? NSNumber)?.int64Value ?? 0
                self.clipInfos[path] = i
                self.clipInfoLoading.remove(path)
                self.followLoopClip()
            }
        }
        return nil
    }

    private static func codecName(_ t: FourCharCode) -> String {
        switch t {
        case kCMVideoCodecType_H264: return "H.264"
        case kCMVideoCodecType_HEVC: return "HEVC"
        case kCMVideoCodecType_AppleProRes422, kCMVideoCodecType_AppleProRes422HQ, kCMVideoCodecType_AppleProRes422LT,
             kCMVideoCodecType_AppleProRes422Proxy: return "ProRes 422"
        case kCMVideoCodecType_AppleProRes4444, kCMVideoCodecType_AppleProRes4444XQ: return "ProRes 4444"
        default:
            let c = [24, 16, 8, 0].map { Character(UnicodeScalar(UInt8((t >> $0) & 0xFF))) }
            return String(c).trimmingCharacters(in: .whitespaces)
        }
    }

    /// Shows the clip's movie file in the Finder.
    func revealClip(_ id: String) {
        guard let c = show.clip(id) else { notify(L("このレイヤーには映像がありません", "This layer has no clip")); return }
        let u = URL(fileURLWithPath: c.path)
        if FileManager.default.fileExists(atPath: u.path) { NSWorkspace.shared.activateFileViewerSelecting([u]) }
        else { notify(L("映像のファイルが見つかりません: \(c.path)", "Movie file not found: \(c.path)")) }
    }

    /// The movie cannot be opened (missing file or failed to load).
    func clipBroken(_ id: String) -> Bool {
        guard let n = transport.orderedNodes.first(where: { $0.id == id })?.node else { return false }
        return n.items.contains(where: { $0.status == .failed }) || missingFiles().contains(n.url.path)
    }

    func clipName(_ id: String) -> String { show.clip(id)?.name ?? L("（なし）", "(none)") }

    // MARK: show files

    func openShow() {
        let p = NSOpenPanel()
        p.allowedContentTypes = [ShowStore.fileType, .json]
        p.message = L("ショーのファイル（.syncshow）を開く", "Open a show file (.syncshow)")
        guard runPanel(p) == .OK, let u = p.url else { return }
        openShow(at: u)
    }

    func openShow(at u: URL) {
        guard let s = ShowStore.read(u) else { notify(L("開けませんでした: \(u.lastPathComponent)", "Couldn't open: \(u.lastPathComponent)")); return }
        saveNow()   // finish writing the previous file first
        receivedURL = nil   // a show opened by hand drops the received one
        showFile = u.path
        fileShow = s
        applyShow(chooseSeat(s, asking: true))
        selectedOutput = show.outputs.first?.id
        notify(L("ショー: \(u.lastPathComponent)", "Show: \(u.lastPathComponent)"))
        tellOldTransforms(show)
    }

    func saveShowAs() {
        let p = NSSavePanel()
        p.allowedContentTypes = [ShowStore.fileType]
        p.nameFieldStringValue = showFile.map { ($0 as NSString).lastPathComponent } ?? "show.syncshow"
        p.message = L("ショーを保存（映像は同じフォルダに置くと、ほかの Mac でもそのまま開けます）", "Save the show (keep the clips in the same folder so other Macs can open it as is)")
        guard runPanel(p) == .OK, let u = p.url else { return }
        if ShowStore.write(show, to: u) { showFile = u.path; fileShow = show; notify(L("保存: \(u.lastPathComponent)", "Saved: \(u.lastPathComponent)")) }
        else { notify(L("保存できませんでした", "Couldn't save")) }
    }

    func applyShow(_ s: Show) {
        // Another show or seat (opened, the practice show): undo starts again from here.
        undoing = true; show = s; undoing = false
        undoStack.removeAll(); redoStack.removeAll()
        layerViewSort = nil; clipViewSort = nil   // another show: its own order (check 75 N2)
        fixSelection()
    }

    // MARK: show sharing (docs/protocol.md "Show sharing")

    /// Where the show received from the master is kept (nil = this Mac uses its own show). While set,
    /// changes are written there and never to this Mac's own show file or current.syncshow.
    private(set) var receivedURL: URL?
    private var shareWork: DispatchWorkItem?

    /// Master: hand out the open show (a moment after the last change, so dragging does not re-hash it every frame).
    private func scheduleShare() {
        guard master != nil else { return }
        shareWork?.cancel()
        let w = DispatchWorkItem { [weak self] in self?.updateShare() }
        shareWork = w
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3, execute: w)
    }

    private func updateShare() {
        shareWork?.cancel()
        master?.setSharedShow(ShowShare.payload(for: show))
        var files = show.clips.map(\.path)
        for seat in show.seats { for o in seat.outputs { for l in o.layers { if let m = l.mask { files.append(m) } } } }
        master?.setFootage(files)
    }

    /// Follower: use the show the master handed out. The footage is looked up by file name where this
    /// Mac's own show keeps it; a movie that is not there shows up as "素材がない" in the ping.
    func receiveShow(_ data: Data, ref: ShowRef) {
        guard master == nil, var t = try? JSONDecoder().decode(Show.self, from: data), !t.clips.isEmpty else { return }
        // This Mac's seat: the one chosen for this show before, else the same one as now (same show or same name).
        let remembered = ShowStore.rememberedSeat(t)
        t = chooseSeat(t, asking: false)
        if opts.seat == nil, remembered == nil {
            if show.id == t.id, t.seats.contains(where: { $0.id == show.seatID }) { t.seatID = show.seatID }
            else if let st = t.seats.first(where: { $0.name == show.seat.name }) { t.seatID = st.id }
        }
        var folders: [URL] = []
        func add(_ u: URL) { let d = u.standardizedFileURL; if !folders.contains(d) { folders.append(d) } }
        for c in show.clips { add(URL(fileURLWithPath: c.path).deletingLastPathComponent()) }
        if let f = showFile {
            let d = URL(fileURLWithPath: f).deletingLastPathComponent()
            add(d); add(d.appendingPathComponent("movies")); add(d.appendingPathComponent("masks"))
        }
        let fm = FileManager.default
        func find(_ p: String) -> String {
            let name = (p as NSString).lastPathComponent
            for d in folders {
                let c = d.appendingPathComponent(name).path
                if fm.fileExists(atPath: c) { return c }
            }
            return (folders.first ?? ShowStore.base).appendingPathComponent(name).path
        }
        for i in t.clips.indices { t.clips[i].path = find(t.clips[i].path) }
        for k in t.seats.indices {
            for o in t.seats[k].outputs.indices {
                for l in t.seats[k].outputs[o].layers.indices {
                    if let m = t.seats[k].outputs[o].layers[l].mask { t.seats[k].outputs[o].layers[l].mask = find(m) }
                }
            }
        }
        let dir = ShowStore.base.appendingPathComponent("received", isDirectory: true)
        try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
        let safeID = String(t.id.filter { $0.isLetter || $0.isNumber || $0 == "-" || $0 == "_" }.prefix(64))
        let url = dir.appendingPathComponent((safeID.isEmpty ? "show" : safeID) + ".syncshow")
        let isNew = receivedURL == nil || show.id != t.id || show.seats.count != t.seats.count
        guard ShowStore.write(t, to: url) else { return }
        receivedURL = url
        var wanted = t.clips.map { FootageFetcher.Want(name: ($0.path as NSString).lastPathComponent, path: $0.path) }
        for seat in t.seats { for o in seat.outputs { for l in o.layers { if let m = l.mask { wanted.append(.init(name: (m as NSString).lastPathComponent, path: m)) } } } }
        footageWants = wanted
        if showFile != nil { detachShowFile(forget: false) }
        applyShow(t)
        selectedOutput = show.outputs.first?.id
        if isNew {
            notify(L("マスターのショーを受け取りました（Seat \(t.seats.count) つ、いまは「\(t.seat.name)」）",
                     "Received the master's show (\(t.seats.count) seats, this Mac is “\(t.seat.name)”)"))
        }
    }

    // MARK: footage sharing, follower side (docs/protocol.md "Footage sharing")

    private let footage = FootageFetcher()
    private var footageWants: [FootageFetcher.Want] = []
    /// What the fetcher is doing now, for the ping and the window (nil = idle).
    private var footageStatus: String?
    private var footageWired = false
    /// Different files that are complete and wait for the next loop start (path → since).
    private var pendingSwaps: [String: Double] = [:]
    private var swapTimer: Timer?

    private func wireFootage() {
        guard !footageWired else { return }
        footageWired = true
        footage.onStatus = { [weak self] s in self?.footageStatus = s }
        footage.onFile = { [weak self] path in
            self?.reloadFootage(Set([path]))
            self?.notify(L("素材を受け取りました: \((path as NSString).lastPathComponent)", "Received footage: \((path as NSString).lastPathComponent)"))
        }
        footage.onReplace = { [weak self] path in
            guard let self else { return }
            self.pendingSwaps[path] = hostNow()
            if self.swapTimer == nil {
                let t = Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { [weak self] _ in self?.trySwaps() }
                RunLoop.main.add(t, forMode: .common)
                self.swapTimer = t
            }
        }
    }

    /// Follower: the master's address on every beacon. Only a show received from the master is fed from it.
    private func footageHost(_ host: String, _ port: Int) {
        guard master == nil, receivedURL != nil, !footageWants.isEmpty else { return }
        wireFootage()
        footage.update(host: host, port: port, wants: footageWants)
    }

    /// A different file has arrived: put it in place when the loop starts again (or at once when stopped), so the picture is not cut in the middle.
    private func trySwaps() {
        let playing = transport.schedule?.playing ?? false
        let atStart = transport.currentPosition() < 0.3
        let due = pendingSwaps.filter { !playing || atStart || hostNow() - $0.value > max(30, transport.duration + 5) }.map(\.key)
        guard !due.isEmpty else { return }
        var done = Set<String>()
        for p in due {
            pendingSwaps[p] = nil
            if footage.commit(p) { done.insert(p) }
        }
        if !done.isEmpty { reloadFootage(done) }
        if pendingSwaps.isEmpty { swapTimer?.invalidate(); swapTimer = nil }
    }

    private func reloadFootage(_ paths: Set<String>) {
        transport.reload(paths: paths)
        transport.setClips(show.seatClips)
        applyAudio()
        missingCache = (-10, [])
    }

    // MARK: role & audio

    func setRole(master wantMaster: Bool) {
        if wantMaster {
            if master == nil {
                let initial = follower?.localSchedule()
                // Outrank every master heard so far, whatever this Mac's wall clock says.
                let since = max(Date().timeIntervalSince1970, (follower?.highestSince ?? 0) + 0.001)
                follower?.stop(); follower = nil
                footage.stop(); pendingSwaps = [:]
                do {
                    let m = try Master(transport: transport, broadcast: opts.broadcast, extraTargets: opts.extra,
                                       initial: initial, since: since,
                                       fileLabel: { [weak self] in self?.show.fileLabel ?? "" },
                                       loopPolicy: { [weak self] in (self?.show.loopTogether ?? true, self?.show.loopLength ?? 0) })
                    m.ident = { [weak self] in self?.showIdent ?? false }
                    m.assign = { [weak self] in self?.seatAssign ?? [:] }
                    m.name = opts.name
                    m.ver = AppModel.version
                    m.onDemote = { [weak self] in
                        // The exhibition-master mark stays: this Mac is still the one to start as master
                        // after a restart (another Mac took over by hand for now).
                        if self?.exhibitMaster == true { self?.exhibitTakenOver = true }
                        self?.notify(self?.exhibitMaster == true
                            ? L("ほかの Mac がマスターになりました（この Mac は「展示のマスター」のままで、次に開くとマスターで始まります）", "Another Mac became master (this Mac stays Exhibition Master and starts as master next time)")
                            : L("ほかの Mac がマスターになったので、フォロワーに戻りました", "Another Mac became master, so this Mac is a follower again"))
                        self?.setRole(master: false)
                    }
                    master = m
                    receivedURL = nil
                    updateShare()
                    notify(L("マスターになりました", "This Mac is now the master"))
                } catch {
                    notify(L("マスターになれません（この Mac で別のマスターが動いていませんか）", "Can't become master (is another master running on this Mac?)"))
                    setRole(master: false)
                    return
                }
            }
        } else {
            let wasMaster = master != nil
            master?.stop(); master = nil
            if follower == nil {
                // A former master keeps playing its own schedule (offset 0) until it has the new clock.
                do {
                    let f = try Follower(transport: transport, provisionalOffset: wasMaster ? 0 : nil)
                    f.report = { [weak self] in
                        guard let self else { return ("", "", nil, nil, "", nil) }
                        let err = self.transport.schedule != nil ? self.transport.maxError * 1000 : nil
                        return (self.opts.name, AppModel.version, err, self.problemNow(), String(self.show.fileLabel.prefix(200)),
                                self.show.seats.count > 1 ? self.show.seat.name : nil)
                    }
                    f.seatChosen = { [weak self] in self?.seatIsChosen }
                    f.onShow = { [weak self] data, ref in self?.receiveShow(data, ref: ref) }
                    f.onMasterHost = { [weak self] host, port in self?.footageHost(host, port) }
                    f.onSeatAssign = { [weak self] a in DispatchQueue.main.async { self?.applySeatAssign(a) } }
                    f.wantDevices = { [weak self] in
                        guard let self else { return false }
                        return self.seatMapWindow?.isVisible == true || (self.control?.isVisible == true && !self.resting)
                    }
                    f.onDevices = { [weak self] list in
                        guard let self else { return }
                        if let list { self.masterDevicesAt = hostNow() }
                        if list != self.masterDevices { self.masterDevices = list }
                    }
                    follower = f
                }
                catch { notify(L("ネットワークのエラー: \(error)", "Network error: \(error)")) }
            }
        }
        isMaster = master != nil
        status.isMaster = isMaster
        refreshTitles()
    }

    private func refreshTitles() {
        for (i, o) in show.outputs.enumerated() { outputs[o.id]?.apply(o, index: i, title: outputTitle(o)) }
        // The version and build (commit) in the title, so each Mac shows which one it runs (Akira 2026-11-26).
        control?.title = L("SyncPlayer \(AppModel.version) — 操作 — ", "SyncPlayer \(AppModel.version) — Control — ") + (isMaster ? L("マスター", "Master") : L("フォロワー", "Follower")) + " — \(opts.name)"
    }

    func toggleRole() { setRoleByHand(master: master == nil) }

    /// Role changed by hand (M, the switch): the "taken over" notice no longer applies.
    func setRoleByHand(master m: Bool) {
        exhibitTakenOver = false
        setRole(master: m)
    }

    /// This Mac is the exhibition master: it opens as master and starts playing by itself.
    /// Kept for this Mac (UserDefaults), not in the show, so copying a show to other Macs does not
    /// make them masters too.
    @Published var exhibitMaster = UserDefaults.standard.bool(forKey: "exhibitMaster") {
        didSet { UserDefaults.standard.set(exhibitMaster, forKey: "exhibitMaster") }
    }

    /// Another master took over while this Mac is the exhibition master (shown in the status).
    private var exhibitTakenOver = false

    func setExhibitMaster(_ on: Bool) {
        exhibitMaster = on
        exhibitTakenOver = false
        if on && master == nil { setRole(master: true) }
    }

    /// Open SyncPlayer when this Mac's user logs in (macOS Login Items). Read once and after changes.
    @Published private(set) var loginItemOn = SMAppService.mainApp.status == .enabled
    var openAtLogin: Bool {
        get { loginItemOn }
        set {
            // Remembered, so a new version with another file name (SyncPlayer 0.3.5.app) is entered again.
            UserDefaults.standard.set(newValue, forKey: "login.wanted")
            do {
                if newValue { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
            } catch {
                notify(L("ログイン時に開く設定ができません: \(error.localizedDescription)", "Can't set Open at Login: \(error.localizedDescription)"))
            }
            if newValue && SMAppService.mainApp.status == .requiresApproval {
                notify(L("システム設定 → 一般 → ログイン項目 で SyncPlayer を許可してください", "Allow SyncPlayer in System Settings → General → Login Items"))
                SMAppService.openSystemSettingsLoginItems()
            }
            loginItemOn = SMAppService.mainApp.status == .enabled
        }
    }

    func applyAudio() {
        transport.setAudio(clipID: show.audioClip ?? show.seatClips.first?.id, on: audioOn,
                           volume: show.audioVolume ?? 1, deviceUID: AudioDevices.resolve(show.audioDevice))
    }

    func setAudioVolume(_ v: Double) {
        show.audioVolume = min(1, max(0, v))
        applyAudio()
    }

    /// uid nil = the system's default output.
    func setAudioDevice(_ uid: String?) {
        show.audioDevice = uid
        applyAudio()
    }

    func setAudio(_ on: Bool) {
        audioOn = on
        applyAudio()
        if show.audioOn != on { show.audioOn = on }   // kept in this Mac's show
        notify(on ? L("音を出します", "Sound on") : L("消音", "Muted"))
    }

    func setAudioClip(_ id: String?) {
        show.audioClip = id
        applyAudio()
    }

    func notify(_ m: String, seconds: Double = 3) {
        // A long notice (an important one) is not replaced by a short one: that one waits (check 65 M1).
        let now = hostNow()
        if seconds < longNotice, now < longUntil {
            DispatchQueue.main.asyncAfter(deadline: .now() + (longUntil - now)) { [weak self] in self?.notify(m, seconds: seconds) }
            return
        }
        if seconds >= longNotice { longUntil = now + seconds }
        message = m; messageUntil = now + seconds
    }
    private let longNotice = 10.0
    private var longUntil = 0.0

    /// A show opened (or read at start) from 0.3.4 or older whose layers in this seat used position,
    /// scale or rotation: they look different now. Told once per show on this Mac, for 15 s, after
    /// the other messages of opening (check 64 M1).
    func tellOldTransforms(_ s: Show) {
        let n = s.oldTransforms
        let key = "toldOldTransforms." + s.id
        guard n > 0, !UserDefaults.standard.bool(forKey: key) else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in
            // Remembered only once it is shown.
            UserDefaults.standard.set(true, forKey: key)
            self?.notify(L("⚠︎ 前の版のショー: レイヤー \(n) 枚の位置・大きさ・回転の見え方が変わりました。Transform で合わせ直す",
                           "⚠︎ Earlier-version show: \(n) layer(s) look different (position, scale, rotation). Adjust under Transform"), seconds: 15)
        }
    }

    // MARK: control window

    /// The colour of the control window (and its dialogs): light or dark (Akira 2026-11-25: two kinds
    /// are enough). Older saved values: grey and black become dark; "auto" (and nothing saved) take
    /// the Mac's appearance at that moment.
    enum UITheme: String, CaseIterable, Identifiable {
        case light, dark
        var id: String { rawValue }
        var label: String { self == .light ? L("ライト", "Light") : L("ダーク", "Dark") }
        static func saved() -> UITheme {
            switch UserDefaults.standard.string(forKey: "ui.theme") {
            case "light": return .light
            case "dark", "gray": return .dark
            default:
                let sys = NSApp.effectiveAppearance.bestMatch(from: [.aqua, .darkAqua])
                return sys == .darkAqua ? .dark : .light
            }
        }
    }
    @Published var uiTheme: UITheme = UITheme.saved() {
        didSet { UserDefaults.standard.set(uiTheme.rawValue, forKey: "ui.theme"); applyTheme() }
    }

    /// English or Japanese for the control window and messages (this Mac only).
    @Published var uiLang: UILang = UILang.current {
        willSet { UILang.current = newValue }
        didSet {
            UserDefaults.standard.set(uiLang.rawValue, forKey: "ui.lang")
            buildMenu(); refreshInfo(); refreshTitles()
            if let w = keyWindow { w.title = L("キー一覧", "Keyboard Shortcuts"); w.contentView = NSHostingView(rootView: KeyListView()) }
        }
    }

    func applyTheme() {
        NSApp.appearance = NSAppearance(named: uiTheme == .light ? .aqua : .darkAqua)
        control?.backgroundColor = UIColors.gap
    }

    private func buildControlWindow() {
        let pv = PictureView(fps: 30)
        guard let pv else { print("Metal is not available"); exit(1) }
        preview = pv
        pv.renderer.background = previewBackground
        pv.renderer.layers = { [weak self] in self?.selectedOutputConfig?.layers ?? [] }
        pv.renderer.frames = { [weak self] clip in self?.transport.frames[clip] }
        pv.renderer.cutOf = { [weak self] l in self?.show.cut(of: l) }
        pv.renderer.blend = { [weak self] in self?.selectedOutputConfig?.blend }
        setupOverlay(pv.overlay, outputID: { [weak self] in self?.selectedOutput },
                     viewAspect: { [weak self] in self?.selectedOutputAspect ?? 16.0 / 9.0 }, preview: true)
        // Click the preview to select the layer under the pointer (frontmost first, like Adobe).
        pv.overlay.pick = { [weak self] p in self?.pickLayer(at: p) }
        // Which layer is on top where the pointer is (true = the selected one): the top one is picked
        // and moved, not the selected one lying under it (Akira 2026-12-03).
        pv.overlay.topIsSelected = { [weak self] p in
            guard let self, let l = self.topLayer(at: p) else { return nil }
            return l.id == self.selectedLayer
        }
        let box = AspectBox(child: pv)
        previewBox = box
        pv.overlay.panBy = { [weak box] dx, dy in box?.panBy(dx, dy) }
        // 100 % is the selected output's own pixels.
        box.outputPixels = { [weak self] in
            // The selected output's display in pixels (the same when windowed or full screen).
            guard let self, let o = self.selectedOutputConfig else { return CGSize(width: 1920, height: 1080) }
            let sc = NSScreen.screens.indices.contains(o.screen) ? NSScreen.screens[o.screen] : (NSScreen.main ?? NSScreen.screens[0])
            return CGSize(width: sc.frame.width * sc.backingScaleFactor, height: sc.frame.height * sc.backingScaleFactor)
        }
        box.onZoom = { [weak self] z in self?.previewZoom = z }

        let screen = NSScreen.main ?? NSScreen.screens[0]
        let vf = screen.visibleFrame
        let w = min(1180, vf.width - 40), h = min(760, vf.height - 40)
        let win = NSWindow(contentRect: NSRect(x: vf.minX + 20, y: vf.minY + 20, width: w, height: h),
                           styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        win.isReleasedWhenClosed = false
        win.minSize = NSSize(width: 960, height: 600)
        win.contentView = NSHostingView(rootView: ControlView(model: self, status: status))
        win.title = L("SyncPlayer \(AppModel.version) — 操作", "SyncPlayer \(AppModel.version) — Control")
        control = win
        updateRepresented()
        // Exhibition (Akira 2026-11-28): this Mac starts without the control window (S shows it).
        // The output windows are put in front in syncOutputs, which takes the keys when the control
        // window is not visible.
        if !hideControlAtStart {
            win.makeKeyAndOrderFront(nil)
        }
        NSApp.activate(ignoringOtherApps: true)
    }

    /// Start without the control window (exhibition Macs that only follow). --hide-control for this
    /// launch only; otherwise the Setup switch, kept for this Mac (UserDefaults), not in the show.
    var hideControlAtStart: Bool { opts.hideControl || startHidden }
    @Published var startHidden = UserDefaults.standard.bool(forKey: "exhibit.hideControl") {
        didSet { UserDefaults.standard.set(startHidden, forKey: "exhibit.hideControl") }
    }

    /// The frontmost visible layer of the selected output that shows a picture at window point p
    /// (0...1, y up). Mesh bends are ignored; crop is respected. Clicking an empty spot deselects everything.
    func pickLayer(at p: SIMD2<Double>) {
        if let l = topLayer(at: p) {
            if selectedLayer != l.id {
                selectedLayer = l.id
                notify(L("レイヤー: \(clipName(l.clipID))", "Layer: \(clipName(l.clipID))"))
            }
            return
        }
        // Nothing under the pointer: deselect everything (Akira 2026-12-03, like Illustrator).
        if selectedLayer != nil || !layerPicks.isEmpty { deselectLayers() }
    }

    /// The frontmost visible layer of the selected output that shows a picture at window point p
    /// (the layers are tried from the top of the stack down, along each one's own bent shape).
    func topLayer(at p: SIMD2<Double>) -> Layer? {
        guard let o = selectedOutputConfig else { return nil }
        let view = selectedOutputAspect
        for l in o.layers.reversed() where l.visible && l.opacity > 0.01 {
            let video = layerAspect(l)
            let q = Warp.corners(l.look, viewAspect: view, videoAspect: video)
            let back = Warp.Place(l.look, corners: q, viewAspect: view).unmap(p)
            guard let uv = Warp.Homography(q).unmap(back.x, back.y), (0...1).contains(uv.x), (0...1).contains(uv.y) else { continue }
            let s = l.look
            guard uv.x >= s.cropL, uv.x <= 1 - s.cropR, uv.y >= s.cropB, uv.y <= 1 - s.cropT else { continue }
            return l
        }
        return nil
    }

    /// The selected output's shape (its window), so the preview matches it.
    var selectedOutputAspect: Double {
        guard let id = selectedOutput, let w = outputs[id] else { return 16.0 / 9.0 }
        return w.viewAspect
    }

    func toggleControl() {
        guard let c = control else { return }
        // By frames: a hidden window may not report its screen.
        let coveredScreen = outputs.values.contains { $0.isFull && $0.window.frame.intersects(c.frame) }
        // Hide only when it is really in front (it may hold the keys while a full-screen output covers it).
        if c.isVisible && c.isKeyWindow && (!coveredScreen || controlRaised) {
            c.orderOut(nil); controlRaised = false; refreshLevels(); return
        }
        // Above a full-screen output on its screen while it is up; S again hides it.
        controlRaised = coveredScreen
        NSApp.activate(ignoringOtherApps: true)
        refreshLevels()
        c.makeKeyAndOrderFront(nil)
    }

    /// The one place that sets window levels. A full-screen output is above the menu bar while
    /// SyncPlayer has not left the front and no open / save panel is up. When another app or a macOS
    /// dialog comes to the front, only the outputs on the main screen (where dialogs and the menu bar
    /// appear) step down; outputs on other screens stay up.
    func refreshLevels() {
        let main = NSScreen.screens.first
        for w in outputs.values {
            let up = w.isFull && !panelOpen && (!leftFront || w.window.screen != main)
            let level: NSWindow.Level = up ? OutputWindow.fullLevel : .normal
            if w.window.level != level { w.window.level = level }
        }
        if let c = control {
            let raise = controlRaised && !leftFront && !panelOpen && outputs.values.contains { $0.isFull }
            let level: NSWindow.Level = raise ? NSWindow.Level(rawValue: OutputWindow.fullLevel.rawValue + 1) : .normal
            if c.level != level { c.level = level }
        }
        // Settings, the key list and Collect Files: opened while an output is full screen, they come
        // above it (check 40 L2). Left open when an output becomes full screen, they are closed, so
        // the full screen shows only the picture (regression 28, check 41 M1).
        let anyFull = outputs.values.contains { $0.isFull }
        let panels = [settingsWindow, keyWindow, collectWindow].compactMap { $0 }
        if anyFull && !wasFull {
            for w in panels where w.isVisible && !raisedPanels.contains(ObjectIdentifier(w)) { w.orderOut(nil) }
        }
        if !anyFull { raisedPanels.removeAll() }
        // The Seat Map stays open into the show (Akira's choice 2026-11-28): it is closed only when it
        // sits on a display that shows a full-screen output (regression 28: that display shows the
        // picture only), and it never comes above an output. On the control Mac's own display it stays.
        if let w = seatMapWindow, w.isVisible, seatMapCovered(w.frame) { w.orderOut(nil) }
        wasFull = anyFull
        let up = anyFull && !leftFront && !panelOpen
        for w in panels {
            let level: NSWindow.Level = up && raisedPanels.contains(ObjectIdentifier(w))
                ? NSWindow.Level(rawValue: OutputWindow.fullLevel.rawValue + 2) : .normal
            if w.level != level { w.level = level }
        }
    }
    private var wasFull = false
    private var raisedPanels = Set<ObjectIdentifier>()
    /// Before showing one of those windows: above the full screen if one is up now.
    private func raisePanel(_ w: NSWindow?) {
        guard let w else { return }
        if outputs.values.contains(where: { $0.isFull }) { raisedPanels.insert(ObjectIdentifier(w)) }
        refreshLevels()
    }

    /// Run an open / save panel. Full-screen outputs sit above the menu bar, so they are lowered
    /// while the panel is up (otherwise it could open behind them), also if the app is left and
    /// entered again meanwhile.
    /// Ask before something that cannot be undone (lowers full-screen outputs while the alert is up).
    /// With `skip` (deleting seats, outputs, layers, clips: all undone with ⌘Z) the window has
    /// "Don't ask again" for that kind; turned back on in Settings (⌘,).
    /// `ok` has no default: each question names its own button (a switch said 消す, Akira 2026-11-26).
    /// `icon`: a small picture of what happens, shown instead of the app's logo (Akira 2026-11-26:
    /// the logo says nothing here). Default: a symbol for the kind of question.
    func confirm(_ title: String, _ detail: String, ok: String, skip: ConfirmKind? = nil,
                 suppressTitle: String? = nil, icon: NSImage? = nil) -> Bool {
        if let k = skip, !asks(k) { return true }
        let skippable = skip != nil
        let a = NSAlert()
        a.icon = icon ?? AlertPicture.symbol(skip == .quit ? "power" : skip == nil ? "questionmark.circle" : "trash")
        a.messageText = title
        a.informativeText = detail
        a.addButton(withTitle: ok)
        a.addButton(withTitle: L("やめる", "Cancel"))
        if skippable {
            a.showsSuppressionButton = true
            a.suppressionButton?.title = suppressTitle ?? L("次から確かめない（⌘Z で戻せます）", "Don't ask again (⌘Z undoes)")
        }
        panelOpen = true
        refreshLevels()
        defer { panelOpen = false; refreshLevels() }
        NSApp.activate(ignoringOtherApps: true)
        let yes = a.runModal() == .alertFirstButtonReturn
        if let k = skip, yes, a.suppressionButton?.state == .on { setAsks(k, false) }
        return yes
    }

    /// Deletions whose confirm window can be turned off (each on its own; asked by default).
    enum ConfirmKind: String, CaseIterable, Identifiable {
        case layer, clip, output, seat, quit
        var id: String { rawValue }
        var label: String {
            switch self {
            case .layer: return L("レイヤーを消すとき", "Deleting layers")
            case .clip: return L("素材から外すとき", "Removing footage")
            case .output: return L("Screen を消すとき", "Deleting screens")
            case .seat: return L("Seat を消すとき", "Deleting seats")
            case .quit: return L("SyncPlayer を終了するとき（⌘Q・Q）", "Quitting SyncPlayer (⌘Q, Q)")
            }
        }
    }
    /// Changed in the confirm window ("Don't ask again") or in Settings (⌘,). This Mac only.
    @Published private var confirmSkips: Set<String> = Set(UserDefaults.standard.stringArray(forKey: "ui.confirmSkips") ?? [])
    func asks(_ k: ConfirmKind) -> Bool { !confirmSkips.contains(k.rawValue) }
    func setAsks(_ k: ConfirmKind, _ on: Bool) {
        if on { confirmSkips.remove(k.rawValue) } else { confirmSkips.insert(k.rawValue) }
        UserDefaults.standard.set(Array(confirmSkips).sorted(), forKey: "ui.confirmSkips")
    }
    func asksBinding(_ k: ConfirmKind) -> Binding<Bool> {
        Binding(get: { self.asks(k) }, set: { self.setAsks(k, $0) })
    }

    /// Set for quits that must not ask (--quit-after).
    var quitWithoutAsking = false
    /// Asked before quitting by hand (Akira 2026-11-26), with "Don't ask again".
    func confirmQuit() -> Bool {
        confirm(L("SyncPlayer を終了しますか？", "Quit SyncPlayer?"),
                L("この Mac の Screen（全画面も）が閉じ、映像が止まります。ほかの Mac はそのまま動きます。", "This Mac's screens (full screen too) close and its picture stops. Other Macs keep playing."),
                ok: L("終了", "Quit"), skip: .quit, suppressTitle: L("次から確かめない", "Don't ask again"))
    }

    func runPanel(_ p: NSSavePanel) -> NSApplication.ModalResponse {
        panelOpen = true
        refreshLevels()
        defer { panelOpen = false; refreshLevels() }
        NSApp.activate(ignoringOtherApps: true)
        return p.runModal()
    }

    /// Pick a mask image for the selected layer.
    func pickMask() {
        guard let o0 = selectedOutput, let l0 = selectedLayer else { return }
        let p = NSOpenPanel()
        p.allowedContentTypes = [.image]
        p.message = L("マスクの画像（白は見える、黒は隠れる。映像と同じ縦横比にする。ショーと同じフォルダに置くと、ほかの Mac でもそのまま使えます）", "Mask image (white shows, black hides; use the clip's aspect ratio; keep it in the show's folder for other Macs)")
        guard runPanel(p) == .OK, let u = p.url else { return }
        guard let gpu = GPU.shared, GPU.loadMask(u.path, device: gpu.device) != nil else {
            notify(L("画像を読めませんでした: \(u.lastPathComponent)", "Couldn't read the image: \(u.lastPathComponent)")); return
        }
        // The show may have changed while the panel was open: find the layer again.
        guard let o = show.outputs.firstIndex(where: { $0.id == o0 }),
              let l = show.outputs[o].layers.firstIndex(where: { $0.id == l0 }) else { return }
        show.outputs[o].layers[l].mask = u.path
    }

    /// A button under the preview asks the right column to show where it is set (Akira 2026-11-26):
    /// the tab, the section opened and scrolled into view.
    struct Reveal: Equatable { var n = 0; var place = "" }
    @Published var inspectorReveal = Reveal()
    func reveal(_ place: String) {
        UserDefaults.standard.set(false, forKey: "ui.hideRight")
        inspectorReveal = Reveal(n: inspectorReveal.n + 1, place: place)
    }

    func toggleEdit(_ m: EditMode) {
        editMode = editMode == m ? .none : m
        // Editing shows its controls on the right: bring the right column back if hidden (check 46 L1).
        if editMode != .none { UserDefaults.standard.set(false, forKey: "ui.hideRight") }
        notify(editMode == .corners ? L("四隅の変形: 点をドラッグ、Tab で次、矢印で 1 px", "Corner pin: drag a point, Tab next, arrows 1 px")
               : editMode == .mesh ? L("曲面メッシュ: 点をドラッグ、Tab で次、矢印で 1 px", "Mesh: drag a point, Tab next, arrows 1 px")
               : editMode == .bezier ? L("Bezier: 点を押すとハンドルが出る。四角いハンドルをドラッグで曲げる", "Bezier: pick a point to show its handles; drag a square handle to bend the curve")
               : L("変形の編集を終了", "Finished editing the warp"))
    }

    // MARK: keys

    /// What the delete key removes: set when a row of a left list is clicked (seat, output, layer,
    /// clip). Each removal asks first. Cleared after use.
    var deleteTarget: (() -> Void)?
    /// The Cut outline editor's selected point: Delete / Backspace remove it while that editor was the
    /// last thing clicked (set by CutShapeEditor; a click anywhere else makes it stale).
    var cutPointDelete: (() -> Void)?
    var cutSelectAll: (() -> Void)?
    var cutEditorClickAt = Date.distantPast
    var lastClickAt = Date.distantPast
    /// What ↑ ↓ move through, set with deleteTarget when a layer or footage row is clicked and
    /// cleared with it (Akira 2026-11-26: pick a row, then move with the arrow keys).
    var arrowTarget: ((Int) -> Void)?

    /// ↑ ↓ in the layer list: the row above or below becomes the selected one (picks are dropped).
    func stepLayerRow(_ d: Int) {
        let order = layersInListOrder.map(\.id)
        guard let cur = selectedLayer, let i = order.firstIndex(of: cur) else { return }
        let j = min(max(i + d, 0), order.count - 1)
        guard j != i else { return }
        rowClicking = true; defer { rowClicking = false }
        layerPicks = []
        selectedLayer = order[j]
    }
    /// ↑ ↓ in the footage list.
    func stepClipRow(_ d: Int) {
        let order = clipsInListOrder.map(\.id)
        guard let cur = selectedClip, let i = order.firstIndex(of: cur) else { return }
        let j = min(max(i + d, 0), order.count - 1)
        guard j != i else { return }
        clipPicks = []
        selectedClip = order[j]
    }

    private func installKeys() {
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] e in
            guard let self else { return e }
            // Only in our own windows, and never while a text field is being typed in.
            guard let w = NSApp.keyWindow, w === self.control || self.outputs.values.contains(where: { $0.window === w })
            else { return e }
            if w.firstResponder is NSText {
                // esc leaves the field without keeping what was typed (FieldEsc), so space and the
                // arrows work again.
                if e.keyCode == 53 { FieldEsc.at = ProcessInfo.processInfo.systemUptime; w.makeFirstResponder(nil); return nil }
                return e
            }
            // After a layer or footage row is clicked, ↑ ↓ move the selection in that list, not the playhead.
            // Also while E / W editing: the list was clicked after the preview, so the arrows go to the
            // list (Akira's ↑ ↓ did nothing with W on: they moved a mesh point). A click on the
            // preview clears this, and then the arrows move the point again.
            if (e.keyCode == 125 || e.keyCode == 126), let step = self.arrowTarget, w === self.control,
               !e.modifierFlags.contains(.command) {
                step(e.keyCode == 125 ? 1 : -1)
                return nil
            }
            // The layer or footage list has the keyboard (clicked) but the row's click did not set
            // the target: tell the list from its rows (Akira 2026-11-26).
            if (e.keyCode == 125 || e.keyCode == 126), w === self.control,
               !e.modifierFlags.contains(.command), let t = w.firstResponder as? NSTableView, let k = ListMark.kind(of: t) {
                let d = e.keyCode == 125 ? 1 : -1
                if k == .layers {
                    if self.selectedLayer == nil { self.selectedLayer = self.layersInListOrder.first?.id } else { self.stepLayerRow(d) }
                } else {
                    if self.selectedClip == nil { self.selectedClip = self.clipsInListOrder.first?.id } else { self.stepClipRow(d) }
                }
                return nil
            }
            if (e.keyCode == 125 || e.keyCode == 126) && w.firstResponder is NSTableView { return e }
            return self.key(e) ? nil : e
        }
        // A click anywhere outside the text field being typed in leaves it. Otherwise a field
        // clicked once (a name, a number) kept the keys, and space no longer played (Pro, 2026-11-25).
        clickMonitor = NSEvent.addLocalMonitorForEvents(matching: .leftMouseDown) { [weak self] e in
            // A click outside the left lists (preview, tabs, output windows) forgets what delete
            // would remove, so delete never removes something picked long ago (check 39).
            AppModel.undoHold = false   // a leftover drag's undo hold ends with the next click (check 47 L3)
            self?.lastClickAt = Date()
            if let self, self.deleteTarget != nil || self.arrowTarget != nil {
                var v: NSView? = nil
                if let w = e.window, let cv = w.contentView {
                    v = cv.hitTest(cv.superview?.convert(e.locationInWindow, from: nil) ?? e.locationInWindow)
                }
                var inList = false
                while let x = v { if x is NSTableView { inList = true; break }; v = x.superview }
                if !inList || e.window !== self.control { self.deleteTarget = nil; self.arrowTarget = nil }
            }
            // A click outside the layer / footage list also takes the keyboard from it (the preview and
            // the icons take no keys, so the list kept it and ↑ ↓ kept moving rows; check 55 M2).
            // Any list in the control window (outputs too, check 57 L4).
            if let c = self?.control, let t = c.firstResponder as? NSTableView {
                var v: NSView? = nil
                if e.window === c, let cv = c.contentView { v = cv.hitTest(cv.superview?.convert(e.locationInWindow, from: nil) ?? e.locationInWindow) }
                var inside = false
                while let x = v { if x === t { inside = true; break }; v = x.superview }
                if !inside { c.makeFirstResponder(nil) }
            }
            guard let w = e.window, let editor = w.firstResponder as? NSTextView, editor.isFieldEditor,
                  let field = editor.delegate as? NSView else { return e }
            let p = field.convert(e.locationInWindow, from: nil)
            // Leave only if that same field is still being typed in (a click on another field moved there).
            // The field editor is shared by the window, so compare the field it is editing.
            if !field.bounds.contains(p) {
                DispatchQueue.main.async {
                    if let now = w.firstResponder as? NSTextView, now.isFieldEditor, (now.delegate as? NSView) === field {
                        w.makeFirstResponder(nil)
                    }
                }
            }
            return e
        }
    }
    private var clickMonitor: Any?

    /// The overlay to nudge in pixels: the selected output's window, else the preview.
    private var nudgeOverlay: EditOverlay? {
        if let id = selectedOutput, let w = outputs[id] { return w.picture.overlay }
        return preview?.overlay
    }

    /// One frame of the longest movie (s), 1/30 s until known.
    private var frameStep: Double {
        let f = transport.primary?.frameDuration ?? 0
        return f > 0 ? f : 1.0 / 30
    }

    func key(_ e: NSEvent) -> Bool {
        let shift = e.modifierFlags.contains(.shift)
        let cmd = e.modifierFlags.contains(.command)
        let editing = editMode != .none
        let px = shift ? 10.0 : 1.0
        var s = selectedLook ?? DisplaySettings()
        let hasLayer = selectedLook != nil

        if cmd {
            guard let c = e.charactersIgnoringModifiers?.lowercased(), let ch = c.first else { return false }
            switch ch {
            case "a" where cutSelectAll != nil && cutEditorClickAt >= lastClickAt && NSApp.keyWindow === control
                           && !(NSApp.keyWindow?.firstResponder is NSTextView):
                cutSelectAll?(); return true      // ⌘A in the Cut outline editor: all points (Illustrator)
            case "o": openShow(); return true
            case "s": saveShowAs(); return true
            case "e" where shift: showCollectWindow(); return true
            case "z": if shift { redoShow() } else { undoShow() }; return true
            case ",": showSettingsWindow(); return true
            case "y" where shift: AppModel.toggleUI("ui.hideStatus"); return true
            case "m" where shift: showSeatMapWindow(); return true
            case "0": AppModel.toggleUI(e.modifierFlags.contains(.option) ? "ui.hideRight" : "ui.hideLeft"); return true
            default: return false   // ⌘Q, copy / paste and the rest go to the menu
            }
        }

        switch e.keyCode {
        case 51, 117:                                                   // delete, forward delete
            // A point of a Cut outline picked in the Footage panel's editor goes first (undoable, no question).
            if !shift, let del = cutPointDelete, cutEditorClickAt >= lastClickAt, NSApp.keyWindow === control {
                del()
                return true
            }
            // Deletes the row last clicked in the left lists (seat, output, layer, clip), asking first.
            // Only in the control window, and only until something outside the lists is clicked.
            guard let del = deleteTarget, !shift, NSApp.keyWindow === control else { return false }
            deleteTarget = nil
            del()
            return true
        case 49: master?.togglePlay(); return true                      // space
        case 48: nudgeOverlay?.selectNext(shift ? -1 : 1); return true   // tab
        case 53: if editing { toggleEdit(editMode) }; return true       // esc
        // Like Premiere / After Effects: ← → one frame (shift: 1 s), ↑ to the start, ↓ to 3 s before
        // the loop point (to look at the seam). While editing corners they move the point.
        case 123:                                                       // ←
            if editing { nudgeOverlay?.nudge(dx: -px, dy: 0) } else { master?.jump(by: shift ? -1 : -frameStep) }
            return true
        case 124:                                                       // →
            if editing { nudgeOverlay?.nudge(dx: px, dy: 0) } else { master?.jump(by: shift ? 1 : frameStep) }
            return true
        case 125:                                                       // ↓
            if editing { nudgeOverlay?.nudge(dx: 0, dy: -px) }
            else if transport.duration > 3 { master?.jump(to: transport.duration - 3) }
            return true
        case 126:                                                       // ↑
            if editing { nudgeOverlay?.nudge(dx: 0, dy: px) } else { master?.jump(to: 0) }
            return true
        default: break
        }

        guard let c = e.charactersIgnoringModifiers?.lowercased(), let ch = c.first else { return false }
        switch ch {
        case "r": master?.jump(to: 0)
        case "m": toggleRole()
        case "s": toggleControl()
        case "i": setInfoShown(!infoShownNow)
        case "h", "?":
            showHelp.toggle()
            defer { objectWillChange.send() }   // the I switch under the preview follows both ways (check 48 L5, 49 L4)
            if showHelp {
                helpSaved = (infoHidden, infoOnFull)
                infoHidden = false; infoOnFull = true
            } else if let h = helpSaved {
                (infoHidden, infoOnFull) = h   // back to how it was before H

                helpSaved = nil
            }
            refreshInfo()
        case "f": toggleFullscreen()
        case "d": moveToNextScreen()
        case "o": selectNextOutput()
        case "l": selectNextLayer()
        case "a": setAudio(!audioOn)
        case "n": showIdent.toggle()
        case "t": showLabels.toggle()
        case "p": handTool.toggle()
        case "v": handTool = false   // the selection (arrow) tool, the default
        case "z": if shift { fitPreviewToLayer() } else { return false }
        case "q": NSApp.terminate(nil)
        case "g", "e", "w", "b", "+", "=", "-", "_", "[", "]", "0":
            guard hasLayer else { notify(L("レイヤーを選んでください", "Select a layer")); return true }
            switch ch {
            case "g": s.showGrid.toggle()
            case "e": toggleEdit(.corners); return true
            case "w": toggleEdit(.bezier); return true   // one mesh mode with handles (Akira 2026-12-03)
            case "b": toggleEdit(.bezier); return true
            case "+", "=": s.scale *= shift ? 1.1 : 1.01
            case "-", "_": s.scale /= shift ? 1.1 : 1.01
            case "[": s.rotation += shift ? 5 : 0.5
            case "]": s.rotation -= shift ? 5 : 0.5
            default:
                switch editMode {
                case .corners: s.resetCorners()
                case .mesh: s.resetMesh()
                case .bezier: s.resetMesh(); s.resetMeshTangents()
                case .none: s.resetTransform()
                }
            }
            updateLook(s)
        default: return false
        }
        return true
    }

    // MARK: status

    private var tickCount = 0
    /// While playing, the control window rests when nobody uses it: the preview stops drawing and
    /// the words update once a second, so the outputs keep the Mac's time (Akira 2026-11-26:
    /// "再生中は無駄な機能は停止して、操作が再開したら開始"). Any mouse or key use wakes it.
    /// Hiding the control window (S) rests it as well.
    @Published private(set) var resting = false
    /// The show is playing (for views that should be lighter then, such as the footage preview).
    @Published private(set) var showPlaying = false
    /// When the show started playing (nil while stopped), for the time played in the status and log
    /// (Akira 2026-11-26: "再生してからの累積時間を debug でも").
    private var playingSince: Double?
    private var droppedAtPlay = 0
    private var lowestDraw: Double?
    private var droppedMinute: (at: Double, base: Int, last: Int) = (0, 0, 0)
    /// Clear in the status: the counts, and the play-time drop counts with them (check 69 L1).
    func clearCounts() {
        transport.resetCounts()
        droppedAtPlay = 0; droppedMinute = (hostNow(), 0, 0)
    }
    /// Frames skipped over all clips since the app started.
    var droppedTotal: Int { transport.frames.values.reduce(0) { $0 + $1.framesDropped } }
    /// One line for the status: time played, frames dropped since Play and in the last minute, lowest draw rate.
    var playLoadText: String {
        guard playingSince != nil else { return L("停止中", "stopped") }
        return String(format: L("再生 %@  落ちたコマ %d（直前の 1 分 %d）  描画の最低 %@", "played %@  dropped %d (last minute %d)  lowest draw %@"),
                      playedText, max(0, droppedTotal - droppedAtPlay), droppedMinute.last,
                      lowestDraw.map { String(format: "%.0f fps", $0) } ?? "–")
    }
    /// Time played since Play, as 1:23:45 (0:00:00 while stopped).
    var playedText: String {
        let t = Int(playingSince.map { max(0, hostNow() - $0) } ?? 0)
        return String(format: "%d:%02d:%02d", t / 3600, t / 60 % 60, t % 60)
    }
    /// Seconds without use before resting (0 = never rest). Kept per Mac.
    var restAfter: Double {
        get { UserDefaults.standard.object(forKey: "ui.restAfter") as? Double ?? 10 }
        set { UserDefaults.standard.set(newValue, forKey: "ui.restAfter"); objectWillChange.send() }
    }
    private var lastUse = hostNow()
    private var useMonitor: Any?

    private func watchUse() {
        control?.acceptsMouseMovedEvents = true
        useMonitor = NSEvent.addLocalMonitorForEvents(matching: [.mouseMoved, .leftMouseDown, .rightMouseDown, .otherMouseDown, .leftMouseDragged,
                                                                 .rightMouseDragged, .otherMouseDragged, .scrollWheel, .magnify,
                                                                 .keyDown, .flagsChanged]) { [weak self] e in
            guard let self else { return e }
            if e.window === self.control || e.type == .keyDown {
                self.lastUse = hostNow()
                if self.resting { self.updateResting() }
            }
            return e
        }
    }

    private func updateResting() {
        let playing = transport.schedule?.playing ?? false
        let hidden = !(control?.isVisible ?? false) || (control?.isMiniaturized ?? false)
        let idle = restAfter > 0 && hostNow() - lastUse > restAfter
        let on = playing && (hidden || idle) && editMode == .none
        guard on != resting else { return }
        resting = on
        preview?.setResting(on, text: L("再生中は休んでいます（マウスかキーで戻る）", "Resting while playing (move the mouse or press a key)"))
    }

    private func tick() {
        transport.tick()
        tickCount += 1
        updateCursor()
        let keepAwake = (transport.schedule?.playing ?? false) || outputs.values.contains { $0.isFull }
        if keepAwake && awake == nil {
            awake = ProcessInfo.processInfo.beginActivity(options: [.idleDisplaySleepDisabled, .idleSystemSleepDisabled],
                                                          reason: "SyncPlayer: playing or showing full screen")
        } else if !keepAwake, let a = awake {
            ProcessInfo.processInfo.endActivity(a); awake = nil
        }
        let p = transport.schedule?.playing ?? false
        if p != showPlaying {
            showPlaying = p; playingSince = p ? hostNow() : nil
            droppedAtPlay = droppedTotal; lowestDraw = nil; droppedMinute = (hostNow(), droppedTotal, 0)
        }
        if p {
            // Lowest draw rate since Play, skipping the first 5 s (clips loading), and drops in the last minute.
            if let since = playingSince, hostNow() - since > 5, let r = outputs.values.map({ $0.picture.renderer.drawRate }).filter({ $0 > 0 }).min() {   // a Screen not drawing yet is left out (check 69 L3)
                lowestDraw = min(lowestDraw ?? r, r)
            }
            if hostNow() - droppedMinute.at >= 60 { droppedMinute = (hostNow(), droppedTotal, max(0, droppedTotal - droppedMinute.base)) }
        }
        updateResting()
        // Resting: the control window's words once a second instead of five times.
        guard tickCount % (resting ? 20 : 4) == 0 else { return }
        status.position = transport.displayTime()
        status.duration = transport.duration
        status.playing = transport.schedule?.playing ?? false
        let lines = statusLines()
        if status.lines != lines { status.lines = lines }
        // The whole control window redraws when peers changes: offsets (rounded to 0.1 ms)
        // update at most once a second, a Mac coming, going or changing its version at once.
        let ps = (master?.peers ?? []).map { p -> Master.Peer in
            var q = p; q.at = 0; q.err = q.err.map { ($0 * 10).rounded() / 10 }; return q
        }
        if ps != peers {
            let shape = { (a: [Master.Peer]) in a.map { [$0.name, $0.ver, $0.warn ?? "", $0.file ?? "", $0.seat ?? ""] } }
            let now = hostNow()
            if shape(ps) != shape(peers) || now - peersAt >= 1 { peers = ps; peersAt = now }
        }
        if master != nil && !ps.isEmpty { learned("synced"); autoSeatPeers(ps) }
        // The list of machines for the followers' Seat Map and Connected Macs: once a second from the master;
        // a follower forgets the master's list when it has not been renewed for 6 s.
        if let m = master, hostNow() - devicesSentAt >= 1 {
            devicesSentAt = hostNow()
            m.setDevices(own: DeviceInfo(name: String(opts.name.prefix(40)), os: "mac", seat: show.seat.name,
                                         ver: AppModel.version, err: nil, warn: ownProblem().map { String($0.prefix(60)) }, master: true))
        }
        if masterDevices != nil, hostNow() - masterDevicesAt > 6 { masterDevices = nil }
        // On a multiple of 20 so it still runs while resting (check 67 L2).
        if tickCount % 100 == 0 { probeNetwork() }
        if tickCount % 20 == 0 { followLoopClip() }   // once a second: a new master, a replaced or undone movie (check 67 L1)
        // Just made full screen by hand (not the exhibition starting): how to get back, for a few seconds.
        let fullNow = Set(outputs.filter { $0.value.isFull }.map(\.key))
        if hostNow() - started > 10 {
            for id in fullNow.subtracting(fullBefore) {
                outputs[id]?.showHint(L("S で操作の窓  ・  I で動作確認の文字  ・  H でキー一覧", "S control window  ·  I info  ·  H keys"), seconds: 4)
            }
        }
        fullBefore = fullNow
        if status.playing && isMaster { learned("played") }   // a follower plays because the master did
        if outputs.values.contains(where: { $0.isFull }) { learned("fullscreen") }
        if showIdent { learned("ident") }
        if let f = follower, f.masterAlive, f.stats.ready, transport.schedule != nil { learned("synced") }
        if show.outputs.contains(where: { $0.layers.contains { $0.mask != nil } }) && !isPractice { learned("mask") }
        let (headline, tone, full) = headlineNow()
        if status.headline != headline { status.headline = headline }
        if status.headlineFull != full { status.headlineFull = full }
        if status.tone != tone { status.tone = tone }
        let short = outputInfo()
        for w in outputs.values { w.layoutInfo(short) }
        for (id, w) in outputs {
            // Shown when N is on here, or when the master has N on (every Mac at once).
            guard showIdent || (follower.map { $0.masterIdent && $0.masterAlive } ?? false), let o = show.outputs.first(where: { $0.id == id }) else { w.layoutIdent(nil); continue }
            // The display the window is really on (numbered as in the control window's screen list);
            // when that differs from the setting (not plugged in, moved by hand), both are shown.
            let real = w.window.screen.flatMap { NSScreen.screens.firstIndex(of: $0) }.map { $0 + 1 }
            let set = o.screen + 1
            let disp = real == nil || real == set ? "Display \(set)" : L("Display \(real!)（設定は \(set)）", "Display \(real!) (set to \(set))")
            w.layoutIdent("\(opts.name)\n\(disp)\n\(o.name)")
        }
        previewBox?.aspect = selectedOutputAspect
        if tickCount % 20 == 0 {
            if editMode != .none { redrawOverlays() }
            // The outline is only on the preview: redraw just that one (the clip's aspect arrives
            // after it loads), not the outputs' overlays (check 61 M4).
            else { preview?.overlay.needsDisplay = true }
        }
    }

    /// The state in plain words for the top of the control window. The state word comes first,
    /// so a narrow window cuts the details, not the state. A problem the detailed status warns
    /// about (cannot open, mask, frames not arriving, a large offset) turns it orange and follows
    /// the state word; a movie name different from the master's is only added at the end.
    private func headlineNow() -> (String, Int, String) {
        var (line, tone) = roleHeadline()
        // The short form for the top bar (Akira 2026-12-01: the long line was cut off): the state word,
        // then the problem in a few words (or the last detail), with the rest in Debug.
        var shortTail: String? = nil
        if let p = problemNow() {
            let brief = p.split(whereSeparator: { ":：（(".contains($0) }).first.map { String($0).trimmingCharacters(in: .whitespaces) } ?? p
            shortTail = "⚠︎ " + String(brief.prefix(24))
        }
        if hostNow() < longUntil, hostNow() < messageUntil, shortTail == nil {
            shortTail = L("⚠︎ お知らせ（Debug に全文）", "⚠︎ Notice (full text in Debug)")
        }
        let roleParts = line.components(separatedBy: " ・ ")
        let compact = ([roleParts[0]] + [shortTail ?? (roleParts.count > 1 ? roleParts[roleParts.count - 1] : nil)].compactMap { $0 }).joined(separator: " ・ ")
        if let p = problemNow() {
            // The state word stays first (a narrow window cuts the end), the problem right after it.
            var parts = line.components(separatedBy: " ・ ")
            parts.insert("⚠︎ \(p)", at: 1)
            line = parts.joined(separator: " ・ "); tone = 2
        }
        // A long (important) notice, e.g. an earlier-version show, also goes here while it lasts:
        // the detailed status may be hidden (Pro test 2026-11-26: it was only seen on the screens).
        if hostNow() < longUntil, hostNow() < messageUntil {
            var parts = line.components(separatedBy: " ・ ")
            parts.insert(message, at: 1)
            line = parts.joined(separator: " ・ "); tone = 2
        }
        // Each Mac may play its own movies on purpose, so a different name is only noted, not orange.
        if let f = follower, let mf = f.masterFile, mf != show.fileLabel {
            line += L(" ・ 映像の名前がマスターとちがう（Mac ごとに別の映像なら問題ない）", " ・ clip names differ from the master (fine if each Mac plays its own clips)")
        }
        return (compact, tone, line)
    }

    private func roleHeadline() -> (String, Int) {
        let playing = transport.schedule?.playing ?? false
        if isMaster {
            let n = peers.isEmpty ? L("フォロワーはまだ見えない", "no followers yet") : L("フォロワー \(peers.count) 台", "\(peers.count) follower(s)")
            return playing ? (L("再生中 ・ この Mac がマスター ・ \(n)", "Playing ・ this Mac is master ・ \(n)"), 1) : (L("停止中 ・ この Mac がマスター（space で再生） ・ \(n)", "Stopped ・ this Mac is master (space to play) ・ \(n)"), 0)
        }
        guard let f = follower else { return (L("準備中", "Starting"), 2) }
        let who = String((f.masterName ?? f.masterHost).prefix(16))
        if transport.schedule == nil {
            return f.masterAlive ? (L("マスター（\(who)）と時計を合わせている…", "Syncing clock with the master (\(who))…"), 2)
                                     : (L("マスター待ち ・ マスターの Mac を開くと、そろって始まる", "Waiting for the master ・ open SyncPlayer on the master Mac"), 2)
        }
        if !f.masterAlive {
            return playing ? (L("再生中 ・ マスターが見えない（この Mac だけで続けている）", "Playing ・ master not seen (continuing alone)"), 2)
                           : (L("停止中 ・ マスターが見えない", "Stopped ・ master not seen"), 2)
        }
        if !f.stats.ready { return (L("マスター（\(who)）と時計を合わせている…", "Syncing clock with the master (\(who))…"), 2) }
        let err = String(format: "%.1f", abs(transport.maxError) * 1000)
        return playing ? (L("再生中 ・ マスター（\(who)）に合わせている ・ ずれ \(err) ms", "Playing ・ following the master (\(who)) ・ error \(err) ms"), 1)
                       : (L("停止中 ・ マスター（\(who)）が止めている", "Stopped ・ stopped by the master (\(who))"), 0)
    }

    /// A small datagram to the broadcast address every 5 s: if it cannot go out, this Mac cannot
    /// reach the others (no Local Network permission, or no network).
    private func probeNetwork() {
        if probe == nil { probe = try? UDPSocket(port: 0, broadcast: true) }
        guard let p = probe else { return }
        p.send(Message(k: "x").encoded(), to: UDPSocket.address(opts.broadcast, Ports.beacon))
        let blocked = [EHOSTUNREACH, ENETUNREACH, EPERM, EACCES].contains(p.lastError)
        if blocked != netBlocked { netBlocked = blocked }
    }

    // MARK: the check before an exhibition (展示の前の点検)

    struct CheckItem: Identifiable {
        let id = UUID()
        /// true = fine, false = needs doing, nil = could not be checked from the app.
        let ok: Bool?
        let text: String
        let fix: String
    }
    @Published private(set) var checks: [CheckItem] = []
    @Published private(set) var checkedAt: Date?
    /// Clear the check results (Akira 2026-11-26: a Clear after checking).
    func clearExhibitCheck() { checks = []; checkedAt = nil }

    func runExhibitCheck() {
        var c: [CheckItem] = []
        func add(_ ok: Bool?, _ text: String, _ fix: String) { c.append(CheckItem(ok: ok, text: text, fix: fix)) }
        add(showFile != nil, L("ショーを保存してある", "The show is saved"), L("上の「保存…」で保存する（再起動のあと、このショーが開く）", "Save with the save button at the top (it opens after a restart)"))
        add(!show.clips.contains { clipBroken($0.id) }, L("映像が全部開ける", "All clips open"), L("左の Footage で「⚠︎ 開けない」の行を右クリックして「差し替え」", "In Footage, right-click the rows marked ⚠︎ › Replace Footage"))
        let masks = show.outputs.flatMap { $0.layers.compactMap(\.mask) }
        add(!masks.contains { !FileManager.default.fileExists(atPath: $0) || GPU.shared?.maskReady($0) == false },
            L("マスクが全部読める", "All masks are readable"), L("Properties のタブのマスクで画像を選び直す", "Choose the image again under Mask in the Properties tab"))
        add(show.outputs.contains { $0.fullscreen }, L("全画面の Screen がある", "A screen is full screen"), L("左の Screen で「全画面にする（F）」を入れる", "Turn on Full Screen (F) under Screens"))
        add(openAtLogin, L("ログインしたら SyncPlayer を開く", "SyncPlayer opens at login"), L("下の「ログインしたら SyncPlayer を開く」を入れる（全台）", "Turn on Open SyncPlayer at Login below (all Macs)"))
        if isMaster {
            add(exhibitMaster, L("この Mac は展示のマスター", "This Mac is the exhibition master"), L("マスターの Mac なら「この Mac を展示のマスターにする」を入れる（1 台だけ）", "On the master Mac, turn on Make This Mac the Exhibition Master (one Mac only)"))
            // Versions are compared among Macs only: Windows and iOS have their own numbers ("-win", "-ios").
            let macPeers = peers.filter { AppModel.comparesVersion(ver: $0.ver, os: $0.os) }
            let other = macPeers.filter { $0.ver != AppModel.version }.count
            add(macPeers.isEmpty ? nil : other == 0,
                macPeers.isEmpty ? L("フォロワーが見えない（ほかの Mac を開いてから点検すると、版もそろっているか見られる）", "No followers seen (open the other Macs first to also check their versions)")
                    : other == 0 ? L("フォロワーの Mac \(macPeers.count) 台が同じ版（\(AppModel.version)）", "\(macPeers.count) follower Mac(s) on the same version (\(AppModel.version))")
                    : L("フォロワーの Mac \(macPeers.count) 台のうち \(other) 台が別の版か古い版（この Mac は \(AppModel.version)）", "\(other) of \(macPeers.count) follower Mac(s) on another or old version (this Mac: \(AppModel.version))"),
                L("版のちがう Mac に、同じ版の SyncPlayer を入れ直す", "Install the same SyncPlayer version on those Macs"))
        } else {
            add(follower?.masterAlive ?? false, L("マスターが見えている", "The master is seen"), L("マスターの Mac を開く。開いているなら同じネットワークか確かめる", "Open the master Mac. If it is open, check the network"))
            add(follower.flatMap { f in f.masterAlive ? (f.masterVer.map { AppModel.comparesVersion(ver: $0, os: nil) ? $0 == AppModel.version : true } ?? false) : nil },
                L("マスターと同じ版", "Same version as the master"), L("同じ版の SyncPlayer を全台に入れる（版が分からないときはマスターが古い版）", "Install the same version on all Macs (unknown means the master is old)"))
        }
        add(!(exhibitTakenOver && exhibitMaster && master == nil), L("展示のマスターは 1 台だけ", "Only one exhibition master"), L("ほかの Mac の「展示のマスター」を切る", "Turn off Exhibition Master on the other Mac"))
        add(!netBlocked, L("ネットワークに届く", "The network is reachable"), L("システム設定 → プライバシーとセキュリティ → ローカルネットワークで SyncPlayer を入れる", "Turn on SyncPlayer in System Settings → Privacy & Security → Local Network"))
        add(!infoShownNow && !showIdent && !showLabels, L("動作確認の文字と名前の表示（I・N・T）を消してある", "Info text and names (I, N, T) are off"), L("I・N・T を切る", "Turn off I, N and T"))
        add(AppModel.pmsetValue("autorestart").map { $0 == "1" }, L("停電のあと電源が戻ると Mac が起動する", "The Mac starts when power returns"),
            L("ターミナルで sudo pmset -a autorestart 1、またはシステム設定の「停電後に自動的に起動」", "sudo pmset -a autorestart 1 in Terminal, or Start up automatically after a power failure in System Settings"))
        add(AppModel.plist("/Library/Preferences/com.apple.loginwindow.plist").map { $0["autoLoginUser"] != nil },
            L("電源を入れると自動でログインする", "It logs in automatically"), L("システム設定 → ユーザとグループ → 自動ログイン", "System Settings → Users & Groups → Automatic login"))
        let su = AppModel.plist("/Library/Preferences/com.apple.SoftwareUpdate.plist")
        add(su.flatMap { ($0["AutomaticallyInstallMacOSUpdates"] as? Bool).map { !$0 } }, L("macOS が勝手にアップデートしない", "macOS doesn't update by itself"),
            L("システム設定 → 一般 → ソフトウェアアップデート → 自動アップデートで「macOS アップデートをインストール」を切る", "System Settings → General → Software Update → Automatic Updates: turn off Install macOS updates"))
        checks = c
        checkedAt = Date()
    }

    private static func plist(_ path: String) -> [String: Any]? {
        NSDictionary(contentsOfFile: path) as? [String: Any]
    }

    /// A value from `pmset -g` (nil when it cannot be read).
    private static func pmsetValue(_ key: String) -> String? {
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/usr/bin/pmset")
        p.arguments = ["-g"]
        let pipe = Pipe()
        p.standardOutput = pipe
        p.standardError = FileHandle.nullDevice
        guard (try? p.run()) != nil else { return nil }
        let data = pipe.fileHandleForReading.readDataToEndOfFile()
        p.waitUntilExit()
        let text = String(decoding: data, as: UTF8.self)
        for line in text.split(separator: "\n") {
            let parts = line.split(whereSeparator: { $0 == " " || $0 == "\t" })
            if parts.first.map(String.init) == key, parts.count >= 2 { return String(parts[1]) }
        }
        return nil
    }

    /// System Settings at Privacy & Security > Local Network.
    func openLocalNetworkSettings() {
        if let u = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_LocalNetwork") {
            NSWorkspace.shared.open(u)
        }
    }

    /// Whether a machine's version is a Mac version to compare with this one. Windows ("0.1.0-win") and
    /// iOS ("-ios") number their own versions, so they are left out (Windows check M2). `os` is what the
    /// ping said; without it the version's ending tells.
    static func comparesVersion(ver: String, os: String?) -> Bool {
        if let os { return os == "mac" }
        return !(ver.contains("-win") || ver.contains("-ios") || ver.contains("-linux"))
    }

    /// The first thing the detailed status warns about, in a few words (nil when all is well).
    func problemNow() -> String? {
        if let mv = follower?.masterVer, AppModel.comparesVersion(ver: mv, os: nil), mv != AppModel.version { return L("版がちがう（マスター \(mv)、この Mac \(AppModel.version)）", "Version differs (master \(mv), this Mac \(AppModel.version))") }
        // A master older than v0.3.3 does not send its version: say so rather than look all right.
        if let f = follower, f.masterAlive, f.masterVer == nil { return L("マスターの版が分からない（古い版かも。全台を同じ版にする）", "Master version unknown (maybe old; use one version on all Macs)") }
        if master != nil {
            if let p = peers.first(where: { $0.ver == "?" && AppModel.comparesVersion(ver: $0.ver, os: $0.os) }) { return L("古い版の Mac がある: \(String(p.name.prefix(16)))（全台を同じ版にする）", "A Mac has an old version: \(String(p.name.prefix(16))) (use one version on all Macs)") }
            if let p = peers.first(where: { AppModel.comparesVersion(ver: $0.ver, os: $0.os) && $0.ver != AppModel.version }) { return L("版がちがう Mac がある: \(String(p.name.prefix(16)))（\(p.ver)）", "A Mac has another version: \(String(p.name.prefix(16))) (\(p.ver))") }
            if let p = peers.first(where: { $0.warn != nil }) { return L("\(String(p.name.prefix(16))) に注意: \(p.warn!)", "Check \(String(p.name.prefix(16))): \(p.warn!)") }
        }
        if exhibitTakenOver && exhibitMaster && master == nil { return L("ほかの Mac がマスター（展示のマスターは 1 台だけ）", "Another Mac is master (only one exhibition master)") }
        return ownProblem()
    }

    /// The first problem of this Mac itself (movies, masks, loading, offset, network), without what
    /// it hears from the others. The Seat Map shows it on the master's own card (check 2 N2).
    func ownProblem() -> String? {
        if let s = footageStatus { return s }
        for (id, n) in transport.orderedNodes where missingFiles().contains(n.url.path) {
            return L("素材がない: \(String(clipName(id).prefix(30)))", "Clip missing: \(String(clipName(id).prefix(30)))")
        }
        for (id, n) in transport.orderedNodes {
            if n.items.contains(where: { $0.status == .failed }) || missingFiles().contains(n.url.path) {
                return L("映像が開けない: \(String(clipName(id).prefix(20)))", "Can't open clip: \(String(clipName(id).prefix(20)))")
            }
        }
        for o in show.outputs {
            for l in o.layers {
                guard let m = l.mask else { continue }
                if missingFiles().contains(m) || GPU.shared?.maskReady(m) == false {
                    return L("マスクが読めない: \(String((m as NSString).lastPathComponent.prefix(20)))", "Can't read mask: \(String((m as NSString).lastPathComponent.prefix(20)))")
                }
            }
        }
        for (id, n) in transport.orderedNodes {
            if !n.ready { return L("読み込み中: \(String(clipName(id).prefix(20)))", "Loading: \(String(clipName(id).prefix(20)))") }
            if transport.frames[id]?.gaveUp == true { return L("コマが届かない: \(String(clipName(id).prefix(20)))", "Frames not arriving: \(String(clipName(id).prefix(20)))") }
        }
        if (transport.schedule?.playing ?? false), follower?.stats.ready ?? isMaster,
           abs(transport.maxError) > 0.02 {
            return String(format: L("ずれが大きい %.0f ms", "Large error %.0f ms"), abs(transport.maxError) * 1000)
        }
        // Last, so it does not hide the problems above; and not for a master on its own (one Mac
        // practising without a network is fine — the exhibition tab still shows the warning).
        if netBlocked && !(master != nil && peers.isEmpty) {
            return L("ネットワークに届かない（ローカルネットワークの許可か、つなぎ方を確かめる）", "Can't reach the network (check Local Network permission or the connection)")
        }
        return nil
    }

    private func roleLine() -> String {
        String(format: "%@ %@  %@\npos %.3f s  error %+.1f ms  jumps %d",
               isMaster ? "MASTER" : "follower", opts.name, show.fileLabel, transport.displayTime(),
               transport.maxError * 1000, transport.resyncCount)
    }

    private func clockLines() -> String {
        var s = ""
        if let c = transport.schedule?.cycle, c > 0 {
            s += String(format: L("\nループ %.3f s（全員いっしょ、短い映像は最後のコマで待つ）", "\nLoop %.3f s (all together; shorter clips hold their last frame)"), c)
        } else if transport.schedule != nil {
            s += L("\nループ: 映像ごとの尺", "\nLoop: each clip's own length")
        }
        if let f = follower {
            let st = f.stats
            s += String(format: "\nmaster %@  clock %@ offset %+.3f ms  rtt %.3f ms",
                        f.masterName.map { "\($0) (\(f.masterHost))" } ?? f.masterHost, st.ready ? "ok" : "learning", st.offset * 1000, st.rtt * 1000)
            if transport.schedule == nil { s += "  (waiting for master)" }
            if let mf = f.masterFile, mf != show.fileLabel { s += L("\n⚠︎ マスターの映像は \(mf)", "\n⚠︎ the master plays \(mf)") }
        } else if let m = master {
            s += m.schedule.playing ? L("\n再生中 — space で停止", "\nPlaying — space to stop") : L("\n停止中 — space で再生", "\nStopped — space to play")
        }
        return s
    }

    /// Text on the output windows.
    private func outputInfo() -> String {
        var s = roleLine() + clockLines()
        if editMode != .none, nudgeOverlay != nil {
            s += L("\n編集: ", "\nEditing: ") + (editMode == .corners ? L("四隅", "corner pin") : editMode == .bezier ? "Bezier" : L("曲面メッシュ", "mesh")) + L("  点 ", "  point ") + "\(selectedHandle + 1)/\(nudgeOverlay?.handleCount ?? 0)"
        }
        if hostNow() < messageUntil { s += "\n" + message }
        if showHelp { s += "\n" + AppModel.keyHelp }
        return s
    }

    private var missingCache: (at: Double, paths: Set<String>) = (-10, [])
    /// Movies and mask images not found on disk, checked at most every 2 s (a sleeping disk can be slow to answer).
    private func missingFiles() -> Set<String> {
        let now = hostNow()
        if now - missingCache.at > 2 {
            let masks = show.outputs.flatMap { $0.layers.compactMap(\.mask) }
            missingCache = (now, Set((transport.orderedNodes.map(\.node.url.path) + masks)
                                        .filter { !FileManager.default.fileExists(atPath: $0) }))
        }
        return missingCache.paths
    }

    /// Rows of the detailed status: each clip's state as well, problems coloured and with what to do.
    private func statusLines() -> [StatusLine] {
        var out: [StatusLine] = []
        func add(_ t: String, _ level: Int = 0, _ fix: String? = nil) {
            out.append(StatusLine(id: out.count, text: t, level: level, fix: fix))
        }
        let maxErr = transport.maxError * 1000
        // An important (long) message first and in orange, so it is seen without scrolling; short ones
        // at the end as before, so the rows don't jump each time (check 67 L3).
        let longNow = hostNow() < messageUntil && hostNow() < longUntil
        if longNow { add(message, 2) }
        add(String(format: "%@ %@  %@", isMaster ? "MASTER" : "follower", opts.name, show.fileLabel))
        add(playLoadText, (droppedMinute.last > 300 && playingSince != nil) ? 2 : 0,
            droppedMinute.last > 300 && playingSince != nil ? L("コマ落ちが多い。素材のプレビューを閉じる、操作の窓を隠す（S）、映像の本数か大きさを減らす", "Many dropped frames. Close the footage preview, hide the control window (S), or use fewer or smaller clips") : nil)
        add(String(format: "pos %.3f s  error %+.1f ms  jumps %d", transport.displayTime(), maxErr, transport.resyncCount),
            abs(maxErr) > 40 ? 3 : abs(maxErr) > 8 ? 2 : 0,
            abs(maxErr) > 8 ? L("ずれが大きい。数秒で戻らないときは、映像の本数か大きさを減らす（目安 1080p 以下、H.264/HEVC）", "Large error. If it doesn't settle in a few seconds, use fewer or smaller clips (about 1080p or less, H.264/HEVC)") : nil)
        if exhibitTakenOver && exhibitMaster && master == nil {
            add(L("この Mac は「展示のマスター」ですが、ほかの Mac がマスターです", "This Mac is Exhibition Master, but another Mac is master"), 3,
                L("「展示のマスター」を入れるのは 1 台だけ。ほかの Mac の設定から外す", "Only one Mac may be Exhibition Master. Turn it off on the other Mac"))
        }
        for o in show.outputs {
            for l in o.layers {
                guard let m = l.mask else { continue }
                let name = (m as NSString).lastPathComponent
                if missingFiles().contains(m) {
                    add(L("マスク \(name) が見つかりません（\(o.name)）— マスクなしで映っています", "Mask \(name) not found (\(o.name)) — showing without it"), 3,
                        L("マスク画像の場所が変わっていないか確かめ、レイヤーのマスクを選び直す", "Check whether the mask image moved, and choose it again for the layer"))
                } else if GPU.shared?.maskReady(m) == false {
                    add(L("マスク \(name) を読めません（\(o.name)）— マスクなしで映っています", "Can't read mask \(name) (\(o.name)) — showing without it"), 3,
                        L("PNG か JPEG の白黒画像にして選び直す", "Use a black-and-white PNG or JPEG and choose it again"))
                }
            }
        }
        if let c = transport.schedule?.cycle, c > 0 {
            add(String(format: L("ループ %.3f s（全員いっしょ、短い映像は最後のコマで待つ）", "Loop %.3f s (all together; shorter clips hold their last frame)"), c))
        } else if transport.schedule != nil {
            add(L("ループ: 映像ごとの尺", "Loop: each clip's own length"))
        }
        if let f = follower {
            let st = f.stats
            add(String(format: "master %@  clock %@  offset %+.3f ms  rtt %.3f ms",
                       f.masterName.map { "\($0) (\(f.masterHost))" } ?? f.masterHost, st.ready ? "ok" : "learning",
                       st.offset * 1000, st.rtt * 1000),
                st.ready ? (st.rtt > 0.020 ? 2 : 1) : 2,
                !st.ready ? L("時計を合わせています。数秒で ok になります", "Syncing the clock. It turns ok in a few seconds")
                    : st.rtt > 0.020 ? L("ネットワークが遅い（rtt 20 ms 超）。有線 LAN か、同じルーターにつなぐ", "Slow network (rtt over 20 ms). Use wired LAN or the same router") : nil)
            if transport.schedule == nil {
                add(L("マスター待ち", "Waiting for the master"), 2, L("マスターの Mac で SyncPlayer が開いているか、同じネットワークか、ローカルネットワークの許可を確かめる", "Check that SyncPlayer is open on the master, the network, and Local Network permission"))
            }
            if let mf = f.masterFile, mf != show.fileLabel {
                add(L("マスターの映像は \(mf)", "The master plays \(mf)"), 2, L("マスターと同じショーファイルを開く", "Open the same show file as the master"))
            }
        } else if let m = master {
            add(m.schedule.playing ? L("再生中 — space で停止", "Playing — space to stop") : L("停止中 — space で再生", "Stopped — space to play"), m.schedule.playing ? 1 : 0)
        }
        for (id, n) in transport.orderedNodes {
            let name = clipName(id)
            if n.items.contains(where: { $0.status == .failed }) || missingFiles().contains(n.url.path) {
                add(L("\(name): 開けません", "\(name): can't open"), 3, L("ファイルの場所が変わったか確かめ、Footage の行を右クリックして「差し替え」で選び直す。開けない形式なら H.264/HEVC の mov・mp4 に書き出す", "Check whether the file moved and choose it again with right-click › Replace Footage in Footage. If the format won't open, export H.264/HEVC mov or mp4"))
            } else if !n.ready {
                add(L("\(name): 読み込み中", "\(name): loading"))
            } else {
                var t = String(format: "%@: %.1f s  error %+.2f ms  avg %+.2f ms  jumps %d  loops %d",
                               name, n.duration, n.lastError * 1000, n.errorEMA * 1000, n.resyncCount, n.loopCount)
                var level = 1
                var fix: String? = nil
                let avg = abs(n.errorEMA * 1000)
                if abs(n.lastError) > n.hardLimit { level = 3; fix = L("大きくずれた。続くときは映像を軽くする（解像度を下げる・本数を減らす）", "Large jump. If it continues, lighten the clips (lower resolution, fewer clips)") }
                else if avg > n.softLimit * 1000 { level = 2; fix = L("少しずれている。jumps が増え続けるなら映像を軽くする", "Slightly off. If jumps keep rising, lighten the clips") }
                if let f = transport.frames[id] {
                    t += String(format: "  %dx%d %@  dropped %d",
                                Int(n.videoSize.width), Int(n.videoSize.height), f.format, f.framesDropped)
                    let total = f.framesShown + f.framesDropped
                    if f.gaveUp {
                        t += L("  コマが届かない", "  frames not arriving"); level = 3
                        fix = L("この Mac では表示しきれない。解像度を下げるか本数を減らす", "This Mac can't keep up. Lower the resolution or use fewer clips")
                    } else if f.fellBack {
                        t += L("  形を下げた", "  fell back"); level = max(level, 2)
                        fix = fix ?? L("コマの形を下げて表示中。気になるなら解像度を下げる", "Showing frames in a simpler format. Lower the resolution if it matters")
                    } else if total > 300 && Double(f.framesDropped) / Double(total) > 0.05 {
                        level = max(level, 2)
                        fix = fix ?? L("コマが落ちている（5% 超）。ほかのアプリや画面共有を閉じる、映像を軽くする", "Frames dropping (over 5%). Close other apps or screen sharing, or lighten the clips")
                    }
                }
                add(t, level, fix)
            }
        }
        for o in show.outputs {
            guard let w = outputs[o.id] else { continue }
            let r = w.picture.renderer.drawRate
            add(String(format: L("描画 %@ %.0f fps", "Draw %@ %.0f fps"), o.name, r), r > 0 && r < 50 ? 2 : 0,
                r > 0 && r < 50 ? L("描画が遅い。Screen・レイヤーの数か映像の大きさを減らす", "Drawing is slow. Use fewer screens or layers, or smaller clips") : nil)
        }
        if hostNow() < messageUntil && !longNow { add(message) }
        return out
    }

    func printLog() {
        guard let p = transport.primary else { return }
        let pos = p.position
        var line = String(format: "%.3f\t%@\t%@\tpos=%.3f\terr_ms=%+.2f\tavg_ms=%+.2f\trate=%.4f\tjumps=%d\tloops=%d\tclips=%d\tmaxerr_ms=%+.2f",
                          Date().timeIntervalSince1970, opts.name, master != nil ? "M" : "F",
                          pos.isFinite ? pos : 0, p.lastError * 1000, p.errorEMA * 1000, p.player.rate,
                          transport.resyncCount, p.loopCount, transport.nodes.count, transport.maxError * 1000)
        if let st = follower?.stats {
            line += String(format: "\toffset_ms=%+.3f\trtt_ms=%.3f", st.offset * 1000, st.rtt * 1000)
        }
        // Load check: frames shown / skipped over all clips, and the slowest output's draw rate.
        let fs = Array(transport.frames.values)
        let rates = outputs.values.map { $0.picture.renderer.drawRate }
        line += "\tplayed=" + playedText + String(format: "\tdropped_since_play=%d\tdropped_last_min=%d", max(0, droppedTotal - droppedAtPlay), droppedMinute.last)
        line += String(format: "\tloop_warm=%d\tloop_cold=%d", transport.warmStarts, transport.coldStarts)
        line += String(format: "\tshown=%d\tdropped=%d\tdraw_fps=%.1f\tformats=%@",
                       fs.reduce(0) { $0 + $1.framesShown }, fs.reduce(0) { $0 + $1.framesDropped }, rates.min() ?? 0,
                       Set(fs.map(\.format)).sorted().joined(separator: ","))
        print(line); fflush(stdout)
    }

    func willTerminate() {
        saveNow()
        transport.stopAll()
    }
}

/// A menu item that runs a closure (AppModel is not an NSObject).
final class MenuAction: NSObject {
    private static var all: [MenuAction] = []
    let run: () -> Void
    init(_ run: @escaping () -> Void) { self.run = run }
    @objc func fire(_ sender: Any?) { run() }
    static func item(_ title: String, key: String, _ run: @escaping () -> Void) -> NSMenuItem {
        let a = MenuAction(run)
        all.append(a)
        let i = NSMenuItem(title: title, action: #selector(fire(_:)), keyEquivalent: key)
        i.target = a
        return i
    }
}

struct KeyItem { let key: String; let what: String }
struct KeyGroup { let title: String; let keys: [KeyItem] }

/// When esc left a text field: the field then drops what was typed instead of keeping it.
enum FieldEsc {
    static var at = -10.0
    /// esc was pressed just now (the focus change that follows comes within a moment).
    static var recent: Bool { ProcessInfo.processInfo.systemUptime - at < 0.5 }
}


/// Small pictures for the confirm windows (instead of the app's logo).
enum AlertPicture {
    /// An SF Symbol at the alert's icon size.
    static func symbol(_ name: String) -> NSImage? {
        let cfg = NSImage.SymbolConfiguration(pointSize: 40, weight: .regular)
        return NSImage(systemSymbolName: name, accessibilityDescription: nil)?
            .withSymbolConfiguration(cfg.applying(NSImage.SymbolConfiguration(paletteColors: [.secondaryLabelColor])))
    }

    /// "This Mac: A → B": a Mac, then the seat it leaves (grey) and the one it becomes (blue).
    static func switching(from a: String, to b: String) -> NSImage {
        NSImage(size: NSSize(width: 64, height: 64), flipped: false) { r in
            func box(_ x: CGFloat, _ name: String, _ fill: NSColor) {
                let rect = NSRect(x: x, y: 14, width: 24, height: 24)
                fill.setFill()
                NSBezierPath(roundedRect: rect, xRadius: 5, yRadius: 5).fill()
                let t = String(name.prefix(2)) as NSString
                let attr: [NSAttributedString.Key: Any] = [.font: NSFont.boldSystemFont(ofSize: t.length > 1 ? 10 : 13),
                                                           .foregroundColor: NSColor.white]
                let sz = t.size(withAttributes: attr)
                t.draw(at: NSPoint(x: rect.midX - sz.width / 2, y: rect.midY - sz.height / 2), withAttributes: attr)
            }
            box(1, a, .systemGray)
            box(39, b, .controlAccentColor)
            // The arrow between them.
            let p = NSBezierPath()
            p.move(to: NSPoint(x: 27, y: 26)); p.line(to: NSPoint(x: 37, y: 26))
            p.move(to: NSPoint(x: 33, y: 30)); p.line(to: NSPoint(x: 37, y: 26)); p.line(to: NSPoint(x: 33, y: 22))
            p.lineWidth = 2; p.lineCapStyle = .round; p.lineJoinStyle = .round
            NSColor.labelColor.setStroke(); p.stroke()
            // "Mac" above.
            if let m = NSImage(systemSymbolName: "desktopcomputer", accessibilityDescription: nil)?
                .withSymbolConfiguration(NSImage.SymbolConfiguration(pointSize: 14, weight: .regular)
                    .applying(NSImage.SymbolConfiguration(paletteColors: [.labelColor]))) {
                let s = m.size
                m.draw(in: NSRect(x: r.midX - s.width / 2, y: 44, width: s.width, height: s.height))
            }
            return true
        }
    }
}
