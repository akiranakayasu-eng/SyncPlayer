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
    /// Several Screens picked with ⌘ / ⇧ click in the Screens list (empty = just selectedOutput), like layerPicks.
    @Published var outputPicks: Set<String> = []
    @Published var selectedOutput: String? = nil { didSet { if selectedOutput != oldValue { outputPicks = []; layerPicks = []; layerDeselected = false; fixSelection(); redrawOverlays() } } }
    @Published var selectedLayer: String? = nil {
        didSet {
            if selectedLayer != oldValue { selectedHandle = 0; redrawOverlays() }
            if selectedLayer != nil { layerDeselected = false; selectedLayerFolder = nil }
            // Chosen from the preview, L or a menu (not a click in the list): the ⌘/⇧ group and
            // the delete target no longer match what is shown (check 39).
            if !rowClicking && selectedLayer != oldValue { layerPicks = []; deleteTarget = nil; arrowTarget = nil }
        }
    }
    var rowClicking = false
    /// Nothing is selected on purpose (a click on empty space in the preview, or the selected layer
    /// was hidden; Akira 2026-12-03): fixSelection does not pick the front layer again.
    private var layerDeselected = false
    /// Pick a Screen in the Screens list / menu: no Layer is selected afterwards, and coming back to a Screen keeps
    /// it that way (Akira 2026-12-07; before, the front Layer was picked on every switch). Picking the same Screen again changes nothing.
    func chooseScreen(_ id: String) {
        guard selectedOutput != id else { return }
        selectedOutput = id
        deselectLayers()
    }

    /// Select nothing, like Illustrator's click on empty artboard / Deselect All.
    func deselectLayers() {
        layerDeselected = true
        layerPicks = []
        selectedLayer = nil
        redrawOverlays()
    }
    /// Several layers picked with ⌘ / ⇧ click (empty = just selectedLayer). Same for clips.
    @Published var layerPicks: Set<String> = [] { didSet { if (oldValue.count > 1) != (layerPicks.count > 1) { redrawOverlays() } } }
    @Published var selectedClip: String? = nil
    /// The Cut selected under the selected footage.
    @Published var selectedCut: String? = nil
    @Published var clipPicks: Set<String> = []
    @Published var editMode: EditMode = .none { didSet { selectedHandle = 0; bezierAnchor = 0; redrawOverlays() } }
    /// Bezier mode: the mesh point whose handles show.
    var bezierAnchor = 0
    @Published var selectedHandle = 0 { didSet { redrawOverlays() } }
    @Published var isMaster = false { didSet { refreshTheme() } }
    /// Bumped when the theme colour changes (the role, or this seat's label colour): the control window redraws.
    @Published var themeRev = 0
    func refreshTheme() {
        let t: Int? = isMaster ? nil : (show.seat.color ?? UIColors.defaultLabel)
        if t != UIColors.themeIndex { UIColors.themeIndex = t; themeRev += 1 }
    }
    /// Master: pick a seat's theme colour; a follower asks the master.
    func setSeatColor(_ id: String, _ index: Int) {
        guard let i = show.seats.firstIndex(where: { $0.id == id }), UIColors.labels.indices.contains(index) else { return }
        guard isMaster else { askMasterSeat("scol", seat: show.seats[i].name, arg: String(index), what: L("Seat「\(show.seats[i].name)」の色を変える", "change the colour of seat “\(show.seats[i].name)”")); return }
        show.seats[i].color = index == UIColors.defaultLabel ? nil : index
    }
    @Published var audioOn = false
    /// The .syncshow opened or saved; changes are written to it as well as to current.syncshow.
    @Published var showFile: String? = nil {
        didSet {
            let prev = UserDefaults.standard.string(forKey: "showFile")
            updateRepresented(); UserDefaults.standard.set(showFile, forKey: "showFile")
            if let f = showFile { _ = RecentShows.note(f) }   // opened or saved now: top of File ▸ Open Recent Show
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
    /// The cue layers this node plays for the master's cue commands (docs/design/cue-runtime.md).
    private var cueLayers = CueLayers()
    private(set) var outputs: [String: OutputWindow] = [:]
    var control: NSWindow?
    var preview: PictureView?
    var previewBox: AspectBox?
    /// Where the panels of the control window are (kept per Mac).
    let layoutStore = LayoutStore()
    let workspaceMenu = WorkspaceMenu()
    /// The preview's zoom (nil = fit), shown and chosen under the preview.
    @Published var previewZoom: Double?
    func setPreviewZoom(_ z: Double?) { previewBox?.setZoom(z) }
    /// Zoom the preview to the selected layer (its corners and mesh), at about 90 % so the other
    /// layers show around it (Akira 2026-11-26).
    func fitPreviewToLayer() {
        guard let i = selectedLayerIndex, let box = previewBox else { notify(L("レイヤーを選んでください", "Select a layer")); return }
        guard let r = layerBox(editOutputs[i.o].layers[i.l], viewAspect: box.aspect) else { return }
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
    /// The preview's grid and snapping (Akira 2026-12-07): preview only, never on a Screen. Kept per Mac.
    @Published var previewGrid = UserDefaults.standard.bool(forKey: "previewGrid") { didSet { UserDefaults.standard.set(previewGrid, forKey: "previewGrid"); redrawOverlays() } }
    /// Spacing as a percent of the Screen's width.
    @Published var gridPercent = (UserDefaults.standard.object(forKey: "previewGridPercent") as? Double) ?? 10 {
        didSet {
            // Held inside 1…50 %. Assigning to itself in didSet only stops after one round for a plain stored
            // property; for a @Published one the setter runs didSet again every time, without end (the app
            // closed when a value was picked in the grid pulldown, Akira 2026-12-07). So assign only when it differs.
            let c = min(50, max(1, gridPercent))
            if c != gridPercent { gridPercent = c; return }
            UserDefaults.standard.set(gridPercent, forKey: "previewGridPercent"); redrawOverlays()
        }
    }
    /// Composition guides on the Preview (Akira 2026-12-07): the centre cross, rule of thirds, safe areas. Preview only; kept per Mac.
    @Published var guideCentre = UserDefaults.standard.bool(forKey: "ui.guide.centre") { didSet { UserDefaults.standard.set(guideCentre, forKey: "ui.guide.centre"); redrawOverlays() } }
    @Published var guideThirds = UserDefaults.standard.bool(forKey: "ui.guide.thirds") { didSet { UserDefaults.standard.set(guideThirds, forKey: "ui.guide.thirds"); redrawOverlays() } }
    @Published var guideSafe = UserDefaults.standard.bool(forKey: "ui.guide.safe") { didSet { UserDefaults.standard.set(guideSafe, forKey: "ui.guide.safe"); redrawOverlays() } }
    /// The unit the rulers, guide values and the grid spacing are shown in (% / px / mm; #393). Kept per Mac.
    @Published var previewUnit: PreviewUnit = PreviewUnit(rawValue: UserDefaults.standard.string(forKey: "ui.unit") ?? "") ?? .percent {
        didSet { UserDefaults.standard.set(previewUnit.rawValue, forKey: "ui.unit"); redrawOverlays() }
    }
    /// The selected Screen in px, and in mm when its display reports a size.
    var selectedOutputExtent: ScreenExtent {
        let px = selectedOutputPixels
        var e = ScreenExtent(widthPx: Double(px.width), heightPx: Double(px.height))
        if let o = selectedOutputConfig, NSScreen.screens.indices.contains(o.screen),
           let n = NSScreen.screens[o.screen].deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? NSNumber {
            let mm = CGDisplayScreenSize(CGDirectDisplayID(n.uint32Value))
            if mm.width > 0, mm.height > 0 { e.widthMM = Double(mm.width); e.heightMM = Double(mm.height) }
        }
        return e
    }
    /// The unit really shown: mm falls back to % when the display has no size.
    var shownUnit: PreviewUnit { selectedOutputExtent.has(previewUnit) ? previewUnit : .percent }
    /// Rulers (⌘R) and the guide lines pulled out of them: Preview only, kept per Mac; the guides per Screen (not in the show).
    @Published var rulersOn = UserDefaults.standard.bool(forKey: "ui.rulers") { didSet { UserDefaults.standard.set(rulersOn, forKey: "ui.rulers"); redrawOverlays() } }
    var currentGuides: Guides { selectedOutput.map { Guides.load($0) } ?? Guides() }
    func setCurrentGuides(_ g: Guides) {
        guard let id = selectedOutput else { return }
        Guides.save(g, for: id)
        redrawOverlays()
    }
    /// Double-click on a guide: its value in the shown unit (% / px / mm of the Screen's width / height), typed like the other numbers.
    func askGuideValue(_ current: Double, _ vertical: Bool) -> Double? {
        let ext = selectedOutputExtent, u = shownUnit
        let a = NSAlert()
        a.messageText = vertical ? L("縦のガイドの位置（Screen の幅に対する \(u.symbol)）", "Vertical guide position (\(u.symbol) of the Screen's width)")
                                 : L("横のガイドの位置（Screen の高さに対する \(u.symbol)）", "Horizontal guide position (\(u.symbol) of the Screen's height)")
        let f = NSTextField(frame: NSRect(x: 0, y: 0, width: 120, height: 24))
        f.stringValue = ext.value(current, u, vertical: vertical).map { ScreenExtent.text($0, u) } ?? Guides.percentText(current)
        a.accessoryView = f
        a.addButton(withTitle: L("決める", "Set"))
        a.addButton(withTitle: L("やめる", "Cancel"))
        panelOpen = true
        refreshLevels()
        defer { panelOpen = false; refreshLevels() }
        NSApp.activate(ignoringOtherApps: true)
        guard a.runModal() == .alertFirstButtonReturn else { return nil }
        if u == .percent { return Guides.fraction(fromPercent: f.stringValue) }
        let t = f.stringValue.replacingOccurrences(of: u.symbol, with: "").trimmingCharacters(in: .whitespaces)
        return Double(t).flatMap { ext.fraction($0, u, vertical: vertical) }.map { Guides.clamp($0) }
    }
    /// The crop frame is on the Preview while Properties' Crop is open or after the C key (#391); the transform frame goes faint.
    @Published var cropOpen = false { didSet { redrawOverlays() } }
    @Published var cropKey = false { didSet { redrawOverlays() } }
    var isCropping: Bool { (cropOpen || cropKey) && selectedLook != nil }
    @Published var snapToGrid = (UserDefaults.standard.object(forKey: "snapToGrid") as? Bool) ?? true { didSet { UserDefaults.standard.set(snapToGrid, forKey: "snapToGrid") } }
    @Published var snapToObjects = (UserDefaults.standard.object(forKey: "snapToObjects") as? Bool) ?? true { didSet { UserDefaults.standard.set(snapToObjects, forKey: "snapToObjects") } }
    /// The hand tool (P, the hand in the toolbar): a left drag in the preview pans it. Without it a
    /// left drag edits the selected layer (E), like Illustrator's selection tool (Akira 2026-12-02;
    /// B, the outline switch, is folded into E). Only on the preview.
    @Published var handTool = false {
        didSet {
            redrawOverlays()
            if let ov = preview?.overlay { ov.window?.invalidateCursorRects(for: ov) }
        }
    }
    /// The Cut-path mode of the preview: the selected layer's Cut paths are drawn on the picture and their points
    /// and handles are dragged there (Akira 2026-12-05).
    @Published var cutPathMode = false { didSet { redrawOverlays() } }
    /// Whether the selected layer shows a Cut that has a path to edit.
    var selectedLayerHasCutPath: Bool {
        guard let i = selectedLayerIndex, let c = show.cut(of: editOutputs[i.o].layers[i.l]) else { return false }
        return !c.shape.isEmpty || !c.more.isEmpty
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
    // MARK: presence (docs/protocol.md "Presence")
    private var presenceTable = PresenceTable()
    private let presenceSender = PresenceSender()
    private let presenceBrowser = PresenceBrowser()     // iPhones and iPads cannot broadcast: they advertise over Bonjour instead
    private var presenceTimer: Timer?
    /// Machines heard saying they are here (a follower's fallback when the master gives no list).
    var presenceDevices: [DeviceInfo] {
        let now = hostNow()
        for m in presenceBrowser.heard.values { presenceTable.hear(m, ownName: opts.name, now: now) }   // refreshed while the service is there
        return presenceTable.devices(now: now)
    }
    func hearPresence(_ m: Message) { presenceTable.hear(m, ownName: opts.name, now: hostNow()) }
    /// What this Mac says about itself while it is a follower (every 2 s).
    var presenceMessage: Message {
        var m = Message(k: "h")
        m.name = opts.name; m.ver = AppModel.version; m.os = "mac"
        if transport.schedule != nil { m.err = transport.maxError * 1000 }
        m.warn = problemNow().map { String($0.prefix(60)) }
        if show.seats.count > 1 { m.seat = show.seat.name }
        m.sc = seatIsChosen
        return m
    }
    func startPresence() {
        guard presenceTimer == nil, syncEnabled else { return }   // sync off: no broadcast, no Bonjour
        presenceBrowser.start()
        let t = Timer.scheduledTimer(withTimeInterval: PresenceSender.every, repeats: true) { [weak self] _ in
            guard let self, !self.isMaster, self.syncEnabled else { return }
            self.presenceSender.send(self.presenceMessage)
        }
        RunLoop.main.add(t, forMode: .common)
        presenceTimer = t
    }

    /// The machines in a seat, by name (this Mac included): what the Screens row shows beside the seat name.
    func deviceNames(inSeat seat: String) -> [String] {
        var out: [String] = []
        func add(_ n: String) { if !out.contains(n) { out.append(n) } }
        if show.seat.name == seat { add(opts.name) }
        if isMaster { for p in peers where p.seat == seat { add(p.name) } }
        else if let all = masterDevices { for i in all where i.seat == seat { add(i.name) } }
        else { for i in presenceDevices where i.seat == seat { add(i.name) } }   // no list from the master: the machines heard
        return out
    }
    /// A seat in a menu: its name and the machines in it, so a seat is known by its machine
    /// ("Seat「B」— NAKA-MOUSE, box-1"; "Seat「C」（空き）" when none). Akira 2026-12-05.
    /// "Seat A — nakaMBP2024" (the top bar's seat pulldown).
    func seatBarTitle(_ st: Seat) -> String {
        let names = deviceNames(inSeat: st.name)
        return "Seat " + st.name + (names.isEmpty ? "" : " — " + names.joined(separator: ", "))
    }
    func seatMenuTitle(_ st: Seat, thisMacNote: Bool = false) -> String {
        let names = deviceNames(inSeat: st.name)
        let who = names.isEmpty ? L("（空き）", " (free)") : " — " + names.joined(separator: ", ")
        let note = thisMacNote && st.id == show.seatID ? L("（この Mac）", " (this Mac)") : ""
        return "Seat「\(st.name)」" + who + note
    }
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
    var helpSaved: (Bool, Bool)?
    var message = ""
    var messageUntil = 0.0
    private var saveWork: DispatchWorkItem?
    private var tickTimer: Timer?
    private var logTimer: Timer?
    var keyMonitor: Any?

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
            KeyItem(key: "⌘1 – ⌘6", what: L("ワークスペースを選ぶ", "Choose a workspace")),
            KeyItem(key: "⌥⌘←  ⌥⌘→", what: L("前／次のワークスペース", "Previous / next workspace")),
            KeyItem(key: "⌘↩", what: L("ポインタの下の欄を最大化／戻す", "Maximize / restore the area under the pointer")),
            KeyItem(key: "⇧⌘M", what: L("Seat Map（全部の Seat と機器）", "Seat Map (every seat and machine)")),
            KeyItem(key: "I", what: L("動作確認の文字", "Info text")),
            KeyItem(key: "N", what: L("Mac 名とディスプレイの番号", "Mac names and display numbers")),
            KeyItem(key: "T", what: L("レイヤー名とファイル名", "Layer and file names")),
            KeyItem(key: "V", what: L("選択ツール（既定）: 左ドラッグで素材を動かす・回す（プレビューだけ）", "Selection tool (default): left drag moves or turns a layer (preview only)")),
            KeyItem(key: "'  ;", what: L("プレビューの格子を出す／消す（'）、吸着の入／切（;）。ドラッグ中 ⌃ で逆（プレビューだけ）", "Preview grid on/off ('), snapping on/off (;). Hold ⌃ while dragging for the opposite (preview only)")),
            KeyItem(key: "P", what: L("手のひらツール: 左ドラッグでプレビューを動かす（プレビューだけ）", "Hand tool: left drag pans the preview (preview only)")),
            KeyItem(key: "⇧Z", what: L("プレビューを選んだレイヤーに合わせる", "Fit the preview to the selected layer")),
            KeyItem(key: "⌘C  ⌘V", what: L("Layers で選んだレイヤーを複製（元の手前に重ねる）", "In Layers: copy the picked layers (stacked in front of the originals)")),
            KeyItem(key: "⌘L  ⌥⌘L", what: L("選んだレイヤーをロック／全部外す（Preview で選べず・動かせず・消えない）", "Lock the picked layers / unlock all (not picked, moved or deleted in the Preview)")),
            KeyItem(key: "⌘]  ⌘[", what: L("選んだレイヤーを 1 つ手前へ／奥へ（⇧ で最前面／最背面）", "Bring the picked layers forward / backward (⇧ for front / back)")),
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
            KeyItem(key: "← → ↑ ↓", what: L("プレビューを押したあと: 選んだレイヤーを 1 画素動かす（⇧ で 10 画素）", "After a click in the Preview: nudge the picked layers 1 pixel (⇧ 10)")),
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
        // A saved show with no clips at all is a valid (empty) show; only clips whose files are all gone ask for new ones.
        var missing = s.map { !$0.clips.isEmpty && !$0.clips.contains(where: { FileManager.default.fileExists(atPath: $0.path) }) } ?? true
        // Before asking: match the movies by file name (show file's folder, their old folder, practice folder, bundled samples).
        var relinkedCount = 0
        if missing, let cur = s {
            let folders = showFile.map { [URL(fileURLWithPath: $0).deletingLastPathComponent()] } ?? []
            let r = Practice.relinkByName(cur, folders: folders)
            if r.count > 0 { s = r.show; relinkedCount = r.count }
            missing = !r.show.clips.contains(where: { FileManager.default.fileExists(atPath: $0.path) })
        }
        if relinkedCount > 0 { pendingRelinkNote = L("同封のサンプル映像などに差し替えました（\(relinkedCount) 本）", "Replaced with the bundled sample movies or same-name files (\(relinkedCount))") }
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
                a.informativeText = L("はじめてなら「練習用の映像で始める」がおすすめです。Runway の映像 4 本と丸いマスクの見本を開きます（ダウンロード不要）。自分の映像はあとから足せます。", "New here? Try Start with Practice Clips: it opens 4 Runway clips and a round-mask sample (nothing to download). You can add your own clips later.")
                a.addButton(withTitle: L("練習用の映像で始める", "Start with Practice Clips"))
                a.addButton(withTitle: L("自分の映像を選ぶ…", "Choose My Clips…"))
                if a.runModal() == .alertFirstButtonReturn {
                    practice = Practice.makeShow()
                    if practice == nil { notify(L("練習用の映像を開けませんでした。自分の映像を選んでください", "Couldn't open the practice clips. Please choose your own clips")) }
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
        if show0.outputs.isEmpty {   // an empty Footage gives an empty Screen: black until a Layer is added
            show0.outputs = [OutputConfig(name: L("Screen 1", "Screen 1"), layers: show0.clips.first.map { [Layer(clipID: $0.id)] } ?? [])]
        }
        if let sc = opts.screen { show0.outputs[0].screen = sc }
        if opts.fullscreen { show0.outputs[0].fullscreen = true }
        // The exhibition master (kept per Mac, not in the show) opens as master and plays.
        let startMaster = opts.roleGiven ? opts.master : exhibitMaster
        audioOn = opts.audio ?? show0.audioOn ?? startMaster

        // Sync (docs/design/sync-onoff-passphrase.md): off unless this launch or the setting says on.
        syncWanted = opts.sync ?? UserDefaults.standard.bool(forKey: "syncEnabled")   // a role flag alone does not turn Sync on (Akira 12/7: the default is No-Sync)
        // Protocol 2: Sync needs the room's passphrase (Keychain, or --passphrase for one launch). Without it this Mac stays No-Sync.
        var pass = opts.passphrase.flatMap { SyncPassphrase.isValid($0) ? Sp2.normalize($0) : nil }
        if pass == nil {
            switch SyncPassphrase.read() {
            case .found(let t): pass = t
            case .notSet: if syncWanted { passphraseProblem = L("合言葉が未設定です（Sync 設定で入れてください）", "No passphrase is set (enter one in Sync Settings)") }
            case .unreadable(let st): if syncWanted {
                passphraseProblem = L("合言葉を読めませんでした（キーチェーンの許可が要ります）: ", "Could not read the passphrase (Keychain permission is needed): ") + SyncPassphrase.reason(st)
            }
            }
        }
        hasPassphrase = pass != nil
        if syncWanted, pass == nil, let why = passphraseProblem {
            print("Sync was requested but stays off: \(why)")   // also for --master / --follower launches
        }
        if syncWanted, let pass { Sp2Session.current = Sp2Session(passphrase: pass); syncEnabled = true } else { syncEnabled = false }
        buildControlWindow()
        tellMissingDataFolder()
        if let n = pendingRelinkNote { notify(n); pendingRelinkNote = nil }
        if let why = passphraseProblem, syncWanted, !syncEnabled { notify(L("Sync にできません: ", "Cannot start Sync: ") + why) }
        watchUse()
        startPresence()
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
        Relaunch.clearMarker()
        if Relaunch.wanted { Relaunch.apply(true) }   // the file names this version's app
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
            if layoutStore.layout != nil { layoutStore.activate(.footage) }   // else the first layout reads ui.leftTab
            if n <= show.clips.count { selectedClip = show.clips[n - 1].id }
        }
        if let q = opts.quitAfter {
            DispatchQueue.main.asyncAfter(deadline: .now() + q) { [weak self] in self?.quitWithoutAsking = true; NSApp.terminate(nil) }
        }
    }

    private func absolute(_ p: String) -> String { URL(fileURLWithPath: p).standardizedFileURL.path }

    var recentShowsMenuDelegate: RecentShowsMenu?
    var screensMenuDelegate: ScreensMenu?
    func buildMenu() {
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
        let recentItem = NSMenuItem(title: L("最近のショーを開く", "Open Recent Show"), action: nil, keyEquivalent: "")
        let recentMenu = NSMenu(title: recentItem.title)
        let rm = RecentShowsMenu(self)
        recentShowsMenuDelegate = rm
        recentMenu.delegate = rm
        recentItem.submenu = recentMenu
        file.addItem(recentItem)
        file.addItem(MenuAction.item(L("新規ショー…", "New Show…"), key: "n") { [weak self] in self?.newShow() })
        file.addItem(MenuAction.item(L("いまのショーをクリア…", "Clear This Show…"), key: "") { [weak self] in self?.clearShow() })
        file.addItem(MenuAction.item(L("別名で保存…", "Save As…"), key: "s") { [weak self] in self?.saveShowAs() })
        file.addItem(storageMenuItem())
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
        view.addItem(MenuAction.item(L("欄を最大化／戻す", "Maximize / Restore Area"), key: "\r") { [weak self] in
            self?.layoutStore.toggleMaximized()
        })
        let workspaces = NSMenuItem(title: L("ワークスペース", "Workspace"), action: nil, keyEquivalent: "")
        workspaces.submenu = workspaceMenu.menu(for: self)
        view.addItem(workspaces)
        view.addItem(.separator())
        let map = MenuAction.item("Seat Map", key: "m") { [weak self] in self?.showSeatMapWindow() }
        map.keyEquivalentModifierMask = [.command, .shift]
        view.addItem(map)
        viewItem.submenu = view
        // Screens: pick a Screen, send it to a display, gather all on one display (Akira 2026-12-06); rebuilt on open.
        let screensItem = NSMenuItem()
        main.addItem(screensItem)
        let screensMenu = NSMenu(title: "Screens")
        let sm = ScreensMenu(self)
        screensMenuDelegate = sm
        screensMenu.delegate = sm
        screensItem.submenu = screensMenu
        // Sync: the one place to change Sync / No-Sync (Akira 2026-12-06), see SyncSettings.swift.
        let syncItem = NSMenuItem()
        main.addItem(syncItem)
        let syncMenu = NSMenu(title: "Sync")
        syncMenu.addItem(MenuAction.item(L("Sync 設定…", "Sync Settings…"), key: "") { [weak self] in self?.showSyncSettingsWindow() })
        syncItem.submenu = syncMenu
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
    private func seatMapCovered(_ f: NSRect) -> Bool { outputs.values.contains { $0.covers && $0.window.frame.intersects(f) } }
    /// View ▸ Seat Map (⇧⌘M): every seat and the machine in it (Akira 2026-11-28, its own window).
    func showSeatMapWindow() {
        if seatMapWindow == nil {
            let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 720, height: 480),
                             styleMask: [.titled, .closable, .resizable, .miniaturizable], backing: .buffered, defer: false)
            w.title = "Seat Map"
            w.isReleasedWhenClosed = false
            w.setFrameAutosaveName("SeatMap")
            w.contentView = NSHostingView(rootView: SeatMapView(model: self).toggleStyle(CheckLabelToggleStyle()))
            if w.frame.origin == .zero { w.center() }
            seatMapWindow = w
        }
        // Not raised: over a display with a full-screen output it would cover the picture. By frames
        // (a closed window may not report its screen). On a display with a full-screen output it moves
        // to one without; with no such display it is not opened, because a window hidden behind the
        // outputs would still take the keys (regression 14, 98; check 2 N1).
        if let w = seatMapWindow, seatMapCovered(w.frame) {
            let fulls = outputs.values.filter(\.covers).map { $0.window.frame }
            guard let free = NSScreen.screens.first(where: { sc in !fulls.contains { $0.intersects(sc.frame) } }) else {
                notify(L("Seat Map は全画面の Screen と同じディスプレイには出せない（ほかのディスプレイが無い）。全画面をやめると開ける",
                         "The Seat Map can't open over a full-screen display (no other display). Leave full screen to open it"), seconds: 5)
                return
            }
            w.setFrameOrigin(NSPoint(x: free.visibleFrame.minX + 40, y: free.visibleFrame.maxY - w.frame.height - 40))
        }
        seatMapWindow?.makeKeyAndOrderFront(nil)
    }

    var keyWindow: NSWindow?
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

    /// Set when showDidChange follows up its own change (duplicate Footage merged, sounds following Layers):
    /// the follow-up call must compare against the show before the first change (else a removed Layer's movie
    /// never leaves the transport and keeps sounding), and must not record a second undo step.
    private var changeOrigin: Show?

    private func showDidChange(_ changed: Show) {
        let old = changeOrigin ?? changed
        if changeOrigin == nil { recordUndo(old) }
        changeOrigin = nil
        refreshTheme()
        // The same movie is in Footage once, whatever the way it got there (pick, replace, a show received...).
        var dedup = show
        if dedup.mergeDuplicateClips() {
            if let c = selectedClip, !dedup.clips.contains(where: { $0.id == c }) { selectedClip = nil }
            clipPicks = clipPicks.filter { id in dedup.clips.contains { $0.id == id } }
            changeOrigin = old
            show = dedup
            return
        }
        // Sound follows the Layers: adding a Layer adds its sound, removing the last Layer of a movie removes it.
        if !undoing {
            var withSounds = show
            if withSounds.syncSoundsToLayers(from: old) { changeOrigin = old; show = withSounds; return }
        }
        refreshMeshFits()
        if show.seatClips != old.seatClips || isViewingOtherSeat { syncTransportClips() }
        // A show opened or another seat brings this Mac's sound setting with it.
        var soundChanged = show.seatClips != old.seatClips || show.audioClip != old.audioClip
            || Show.soundClip(of: show.seat) != Show.soundClip(of: old.seat)
            || show.audioVolume != old.audioVolume || show.audioDevice != old.audioDevice
            || Show.sounds(of: show.seat) != Show.sounds(of: old.seat)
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
    /// Master only: the screen each one-screen machine (Pi box, iOS) plays: machine name → screen id. Sent in every beacon.
    var screenAssign: [String: String] = [:]
    /// The screen a one-screen machine plays now: the one picked, else the first of its seat; nil when the seat has none.
    func screenOf(machine: String, seat: String) -> OutputConfig? {
        guard let st = show.seats.first(where: { $0.name == seat }) else { return nil }
        if let id = screenAssign[machine], let o = st.outputs.first(where: { $0.id == id }) { return o }
        return st.outputs.first
    }
    /// Master only: pick the screen a one-screen machine plays.
    func assignScreen(machine: String, screen: OutputConfig) {
        guard isMaster else { return }
        screenAssign[machine] = screen.id
        notify(L("「\(machine)」には Screen「\(screen.name)」だけを映すよう伝えました", "Told “\(machine)” to play only screen “\(screen.name)”"))
    }
    /// The screen each one-screen machine last said it plays: a change means it was picked on the device, and the
    /// later pick wins, so the master takes it (the Seat Map's pulldown then shows it and the beacon `ss` agrees).
    private var reportedScreen: [String: String] = [:]
    private var reportedLayerPick: [String: [String]] = [:]
    /// A one-screen device picked another movie for a layer: give the layer that clip (same as the Layers list's movie chooser).
    func followLayerPicks(_ ps: [Master.Peer]) {
        for p in ps where p.screens == 1 {
            // The device sends its pick for ~10 s only (so a restarted master never replays an old one); a pick is taken once.
            guard let pick = p.layerPick, pick.count == 2 else { reportedLayerPick[p.name] = nil; continue }
            let was = reportedLayerPick[p.name]
            reportedLayerPick[p.name] = pick
            if was != pick, show.clip(pick[1]) != nil { setLayerClip(pick[0], pick[1]) }
        }
    }
    /// Follower: ask the master to move a machine to a seat (the Seat Map's ⇄ here). Sent in the pings for ~10 s.
    private var moveRequestAt: (req: [String], at: Date)?
    var activeMoveRequest: [String]? {
        guard let r = moveRequestAt, Date().timeIntervalSince(r.at) < 10 else { return nil }
        return r.req
    }
    func requestMove(machine: String, seat: String) {
        if isMaster { assignSeat(machine: machine, seat: seat); return }
        moveRequestAt = ([machine, seat], Date())
        notify(L("マスターに「\(machine)」を Seat「\(seat)」にするよう頼みました", "Asked the master to move “\(machine)” to seat “\(seat)”"))
    }
    /// Follower: the show's seats belong to the master (its show replaces ours), so adding, copying, renaming and
    /// deleting here are asked of the master, which does them and sends the changed show back. Sent ~10 s.
    private var seatRequestAt: (req: [String], at: Date)?
    var activeSeatRequest: [String]? {
        guard let r = seatRequestAt, Date().timeIntervalSince(r.at) < 10 else { return nil }
        return r.req
    }
    func askMasterSeat(_ op: String, seat: String = "", arg: String = "", what: String) {
        guard follower?.masterAlive == true else { notify(L("マスターが見つからないので頼めません", "Cannot ask: no master is heard")); return }
        seatRequestAt = ([String(UUID().uuidString.prefix(8)).lowercased(), op, seat, arg], Date())
        notify(L("マスターに頼みました: \(what)（マスターが新しい版のときに効きます）", "Asked the master: \(what) (works when the master is this version)"), seconds: 4)
    }
    private var takenSeatReqs: [String: String] = [:]
    func followSeatRequests(_ ps: [Master.Peer]) {
        for p in ps {
            guard let r = p.seatReq, r.count == 4 else { takenSeatReqs[p.name] = nil; continue }
            guard takenSeatReqs[p.name] != r[0] else { continue }
            takenSeatReqs[p.name] = r[0]
            let st = show.seats.first(where: { $0.name == r[2] })
            switch r[1] {
            case "add": addSeat()
            case "dup": if let st { duplicateSeat(st.id) }
            case "ren": if let st { renameSeat(st.id, r[3]) }
            case "del": if let st { deleteSeat(st.id, confirmed: true) }
            case "scol": if let st, let n = Int(r[3]) { setSeatColor(st.id, n) }
            case "omv": moveOutput(r[2], toSeat: r[3])
            case "odup": duplicateOutput(r[2], toSeat: r[3].isEmpty ? nil : r[3])
            case "odel": deleteOutputAnywhere(r[2])
            case "orn": renameOutput(r[2], r[3])
            default: break
            }
        }
    }
    /// Master: a follower asked to move a machine; take each new request once (the later one wins).
    private var takenMoves: [String: [String]] = [:]
    func followMoveRequests(_ ps: [Master.Peer]) {
        for p in ps {
            guard let r = p.moveReq, r.count == 2 else { takenMoves[p.name] = nil; continue }
            let was = takenMoves[p.name]
            takenMoves[p.name] = r
            if was != r, show.seats.contains(where: { $0.name == r[1] }), ps.contains(where: { $0.name == r[0] }) {
                assignSeat(machine: r[0], seat: r[1])
            }
        }
    }
    func followScreenPicks(_ ps: [Master.Peer]) {
        for p in ps where p.screens == 1 {
            guard let s = p.screen else { continue }
            let was = reportedScreen[p.name]
            reportedScreen[p.name] = s
            if was != nil, was != s, let seat = p.seat, let o = show.seats.first(where: { $0.name == seat })?.outputs.first(where: { $0.id == s }),
               screenAssign[p.name] != s {
                screenAssign[p.name] = s
                notify(L("「\(p.name)」が自分で Screen「\(o.name)」を選びました", "“\(p.name)” picked screen “\(o.name)” on the device"))
            }
        }
    }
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
    func autoSeatPeers(_ ps: [Master.Peer]) {
        guard isMaster, show.seats.count > 1 else { return }
        var taken: [String: Int] = [show.seat.name: 1]
        for p in ps where p.seatChosen != false { if let s = p.seat { taken[s, default: 0] += 1 } }
        // A Pi box (linux) that names no seat (empty or none) and has not chosen one is put in a free seat too: it plays alone.
        func noSeat(_ p: Master.Peer) -> Bool { p.os == "linux" && p.seatChosen != true && (p.seat ?? "").isEmpty }
        let unchosen = ps.filter { ($0.seatChosen == false && $0.seat != nil) || noSeat($0) }.sorted { $0.name < $1.name }
        for p in unchosen {
            let s = p.seat ?? ""
            if let a = seatAssign[p.name], show.seats.contains(where: { $0.name == a }) {   // already told: count where it is going
                taken[a, default: 0] += 1; continue
            }
            if !s.isEmpty, taken[s, default: 0] == 0 { taken[s] = 1; continue }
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
        screenAssign[machine] = nil   // a new seat starts at its first screen
        notify(automatic ? L("「\(machine)」は Seat を選んでいなかったので、空いている Seat「\(seat)」に入れました", "“\(machine)” had not chosen a seat: put it in the free seat “\(seat)”")
                         : L("「\(machine)」を Seat「\(seat)」にするよう伝えました", "Told “\(machine)” to become seat “\(seat)”"))
    }

    /// What the beacon says the master is editing: [seat name, screen id] while it looks at another seat. Master only.
    var editingBeacon: [String]? {
        guard isMaster, isViewingOtherSeat, let id = selectedOutput else { return nil }
        if let l = selectedLayer, selectedOutputConfig?.layers.contains(where: { $0.id == l }) == true { return [viewSeatName, id, l] }
        return [viewSeatName, id]
    }
    private var lastEditing: [String]?

    /// Follower: the master edits a screen of this Mac's seat: select the same screen here, once per new choice
    /// (a screen picked by hand afterwards stays until the master picks another).
    func applyEditing(_ e: [String]) {
        guard !isMaster, e.count == 2 || e.count == 3, e != lastEditing, e[0] == show.seat.name else { return }
        guard let o = show.outputs.first(where: { $0.id == e[1] }) else { return }   // the show has not come yet: next beacon
        lastEditing = e
        if selectedOutput != e[1] { selectedOutput = e[1] }
        // The layer the master has selected there (3rd item), when this Mac's show has it.
        if e.count == 3, o.layers.contains(where: { $0.id == e[2] }), selectedLayer != e[2] {
            layerPicks = []; selectedLayer = e[2]
        }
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
        guard isMaster else { askMasterSeat("add", what: L("Seat を足す", "add a seat")); return }
        var s = show
        let n = s.newSeatName()
        s.seats.append(Seat(name: n, outputs: [OutputConfig(name: L("Screen 1", "Screen 1"))]))
        show = s
        notify(L("Seat「\(n)」を足しました。その Seat の Mac で開き、Seat に選んでください", "Added seat “\(n)”. Open the show on that seat's Mac and choose it there"))
    }

    /// A copy of a seat (its outputs and layers), as a start for a similar place.
    func duplicateSeat(_ id: String) {
        guard let st = show.seats.first(where: { $0.id == id }) else { return }
        guard isMaster else { askMasterSeat("dup", seat: st.name, what: L("Seat「\(st.name)」を複製", "duplicate seat “\(st.name)”")); return }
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

    /// Master only: a screen (with its layers and adjustments) goes from this Mac's seat to another seat,
    /// so one show built on one Mac can be shared out: some screens stay, the rest go to the other PC (Akira 2026-12-04).
    func moveOutput(_ outputID: String, toSeat seatID: String) {
        guard isMaster else { askMasterSeat("omv", seat: outputID, arg: seatID, what: L("Screen を別の Seat へ移す", "move a screen to another seat")); return }
        guard let to = show.seats.firstIndex(where: { $0.id == seatID }),
              let from = show.seats.firstIndex(where: { $0.outputs.contains { $0.id == outputID } }), from != to,
              let o = show.seats[from].outputs.firstIndex(where: { $0.id == outputID }) else { return }
        guard show.seats[from].outputs.count > 1 else { notify(L("Seat には Screen が 1 つ以上要ります", "A seat needs at least one screen")); return }
        var s = show
        let out = s.seats[from].outputs.remove(at: o)
        s.seats[to].outputs.append(out)
        show = s
        if selectedOutput == outputID { selectedOutput = show.outputs.first?.id }
        notify(L("Screen「\(out.name)」を Seat「\(s.seats[to].name)」へ移しました（⌘Z で戻せます）", "Moved screen “\(out.name)” to seat “\(s.seats[to].name)” (⌘Z brings it back)"))
    }

    /// A copy of a screen (with its layers, folders and Slices) in this Mac's seat (toSeat nil) or another seat; the
    /// original stays. The copy gets new ids (a Slice id is unique in the whole show) and sits next to the original.
    func duplicateOutput(_ outputID: String, toSeat seatID: String? = nil) {
        guard isMaster else { askMasterSeat("odup", seat: outputID, arg: seatID ?? "", what: L("Screen を複製", "duplicate a screen")); return }
        guard let from = show.seats.firstIndex(where: { $0.outputs.contains { $0.id == outputID } }),
              let o = show.seats[from].outputs.firstIndex(where: { $0.id == outputID }) else { return }
        let to = seatID.flatMap { id in show.seats.firstIndex(where: { $0.id == id }) } ?? from
        var s = show
        var c = s.seats[from].outputs[o]
        var taken = Set(s.seats.flatMap(\.outputs).flatMap(\.layers).compactMap { $0.cut?.id })
        func freshCutID() -> String {
            var n = 1
            while taken.contains("k\(n)") { n += 1 }
            taken.insert("k\(n)")
            return "k\(n)"
        }
        c.id = UUID().uuidString
        var folderMap: [String: String] = [:]
        for i in c.layerFolders.indices { let n = UUID().uuidString; folderMap[c.layerFolders[i].id] = n; c.layerFolders[i].id = n }
        for l in c.layers.indices {
            c.layers[l].id = UUID().uuidString
            if let f = c.layers[l].folder { c.layers[l].folder = folderMap[f] }
            if var k = c.layers[l].cut { k.id = freshCutID(); c.layers[l].cut = k }
        }
        let names = Set(s.seats[to].outputs.map(\.name))
        var n = 2
        let base = c.name
        while names.contains(c.name) { c.name = base + " \(n)"; n += 1 }
        if to == from { s.seats[to].outputs.insert(c, at: o + 1) } else { s.seats[to].outputs.append(c) }
        show = s
        if to == from, s.seats[from].id == show.seatID { selectedOutput = c.id }
        notify(L("Screen「\(base)」を複製して「\(c.name)」にしました（Seat「\(s.seats[to].name)」。⌘Z で戻せます）", "Duplicated screen “\(base)” as “\(c.name)” (seat “\(s.seats[to].name)”; ⌘Z undoes)"))
    }

    func renameSeat(_ id: String, _ name: String) {
        let n = name.trimmingCharacters(in: .whitespaces)
        guard !n.isEmpty, let i = show.seats.firstIndex(where: { $0.id == id }), show.seats[i].name != n else { return }
        if show.seats.contains(where: { $0.name == n && $0.id != id }) { notify(L("Seat「\(n)」はもうあります", "There is already a seat “\(n)”")); return }
        guard isMaster else { askMasterSeat("ren", seat: show.seats[i].name, arg: n, what: L("Seat「\(show.seats[i].name)」を「\(n)」に改名", "rename seat “\(show.seats[i].name)” to “\(n)”")); return }
        show.seats[i].name = n
    }

    func deleteSeat(_ id: String, confirmed: Bool = false) {
        guard show.seats.count > 1, let st = show.seats.first(where: { $0.id == id }) else { return }
        guard confirmed || confirm(L("Seat「\(st.name)」を消しますか？", "Delete seat “\(st.name)”?"),
                      L("その Seat の Screen とレイヤーがファイルから消えます（⌘Z で戻せます）。映像は消えません。",
                        "Its screens and layers are removed from the file (⌘Z brings them back). Clips are kept."), ok: L("消す", "Delete"), skip: .seat) else { return }
        guard isMaster else { askMasterSeat("del", seat: st.name, what: L("Seat「\(st.name)」を消す", "delete seat “\(st.name)”")); return }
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
            w.contentView = NSHostingView(rootView: CollectView(model: self).toggleStyle(CheckLabelToggleStyle()))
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
            let w = NSWindow(contentRect: NSRect(origin: .zero, size: SettingsView.size),
                             styleMask: [.titled, .closable], backing: .buffered, defer: false)
            w.isReleasedWhenClosed = false
            w.contentView = NSHostingView(rootView: SettingsView(model: self).toggleStyle(CheckLabelToggleStyle()))
            w.center()
            settingsWindow = w
        }
        settingsWindow?.title = L("設定（この Mac）", "Settings (this Mac)")
        raisePanel(settingsWindow)
        settingsWindow?.makeKeyAndOrderFront(nil)
    }
    private var settingsWindow: NSWindow?
    var syncSettingsWindow: NSWindow?
    var boxSetupWindow: NSWindow?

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

    /// File ▸ Storage Location: use another folder for the app's own files (nil = the standard one).
    func setDataFolder(_ url: URL?) {
        saveNow()
        let old = ShowStore.base, new = url ?? ShowStore.standardBase
        let same = old.resolvingSymlinksInPath().standardizedFileURL.path == new.resolvingSymlinksInPath().standardizedFileURL.path
        if !same {
            if ShowStore.nested(old, new) {
                notify(L("いまの保存場所の中や外側のフォルダは選べません", "Can't use a folder inside or around the current storage location")); return
            }
            do { try ShowStore.copyData(from: old, to: new) }
            catch { notify(L("保存場所を変えられませんでした: ", "Couldn't change the storage location: ") + error.localizedDescription); return }
        }
        if let u = url, u.standardizedFileURL.path != ShowStore.standardBase.standardizedFileURL.path {
            UserDefaults.standard.set(u.path, forKey: ShowStore.dataFolderKey)
        } else {
            UserDefaults.standard.removeObject(forKey: ShowStore.dataFolderKey)
        }
        if let r = receivedURL { receivedURL = ShowStore.base.appendingPathComponent("received").appendingPathComponent(r.lastPathComponent) }
        saveNow()
        updateRepresented()
        buildMenu()
        notify(L("保存場所: ", "Storage location: ") + (ShowStore.base.path as NSString).abbreviatingWithTildeInPath)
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
        if let v = viewSeatID, !show.seats.contains(where: { $0.id == v }) || v == show.seatID { viewSeatID = nil }
        let pool = viewSeatOutputs
        if selectedOutput == nil || !pool.contains(where: { $0.id == selectedOutput }) {
            selectedOutput = pool.first?.id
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

    /// The seat whose screens the Screens list, the Preview, Layers and the properties show and edit; nil = this
    /// Mac's own seat. Another seat's screens are edited here while this Mac keeps playing its own seat
    /// ("edit another seat's screens", Akira 2026-12-04): layer edits go through `editOutputs`; what is tied to this
    /// Mac's own windows (Display, Full Screen, add / delete a screen) goes through `selectedOutputIndex`, nil for another seat.
    @Published var viewSeatID: String?
    var viewSeatOutputs: [OutputConfig] {
        if let v = viewSeatID, v != show.seatID, let s = show.seats.first(where: { $0.id == v }) { return s.outputs }
        return show.outputs
    }
    var isViewingOtherSeat: Bool { if let v = viewSeatID { return v != show.seatID && show.seats.contains { $0.id == v } }; return false }
    var viewSeatName: String { isViewingOtherSeat ? (show.seats.first { $0.id == viewSeatID }?.name ?? "") : show.seat.name }

    /// The line over the Preview.
    var previewTitle: String {
        let name: String = selectedOutputConfig?.name ?? L("Screen がありません", "No screens")
        guard isViewingOtherSeat else { return "Preview: " + name }
        let note: String = L("（編集中）", " (editing)")
        return "Preview: Seat " + viewSeatName + " / " + name + note
    }

    /// This Mac's clips plus, while another seat's screens are shown, the clips on that seat's layers: the Preview
    /// needs their pictures (a layer added there showed nothing on the master, Akira 2026-12-05).
    func syncTransportClips() {
        var looked: [Clip] = []
        if isViewingOtherSeat {
            let ids = Set(viewSeatOutputs.flatMap { $0.layers.map(\.clipID) })
            looked = show.clips.filter { ids.contains($0.id) }
        }
        transport.setClips(show.seatClips, also: looked)
    }

    /// Look at another seat's screens (nil or this Mac's seat: back to its own).
    func viewSeat(_ id: String?) {
        viewSeatID = (id == show.seatID) ? nil : id
        syncTransportClips()
        selectedOutput = viewSeatOutputs.first?.id
        redrawOverlays()
    }

    /// This Mac's own seat's selected screen (nil while another seat is shown): what Display, Full Screen, add and delete use.
    var selectedOutputIndex: Int? { show.outputs.firstIndex { $0.id == selectedOutput } }
    /// The shown seat's selected screen, own or another seat's: what editing layers uses (stage 2, Akira 2026-12-04).
    var editOutputIndex: Int? { viewSeatOutputs.firstIndex { $0.id == selectedOutput } }
    /// The shown seat's screens; changing them writes to that seat.
    var editOutputs: [OutputConfig] {
        get { viewSeatOutputs }
        set {
            if isViewingOtherSeat, let i = show.seats.firstIndex(where: { $0.id == viewSeatID }) {
                var s = show; s.seats[i].outputs = newValue; show = s
            } else { show.outputs = newValue }
        }
    }
    /// The same for a copy of the show that is changed and put back as one step.
    func withEdit(_ s: inout Show, _ f: (inout [OutputConfig]) -> Void) {
        if isViewingOtherSeat, let i = s.seats.firstIndex(where: { $0.id == viewSeatID }) { f(&s.seats[i].outputs) }
        else { var o = s.outputs; f(&o); s.outputs = o }
    }
    var selectedOutputConfig: OutputConfig? { editOutputIndex.map { viewSeatOutputs[$0] } }
    /// Several layers picked count as nothing selected here: Properties, the Preview's frame and the Slice editor work
    /// on exactly one layer (Akira 2026-12-05: "when several are picked, show nothing, like no selection").
    var multipleLayersPicked: Bool { layerPicks.count > 1 }
    var selectedLayerIndex: (o: Int, l: Int)? {
        guard !multipleLayersPicked, let o = editOutputIndex, let l = editOutputs[o].layers.firstIndex(where: { $0.id == selectedLayer })
        else { return nil }
        return (o, l)
    }
    var selectedLook: DisplaySettings? { selectedLayerIndex.map { editOutputs[$0.o].layers[$0.l].look } }

    func updateLook(_ s: DisplaySettings) {
        guard let i = selectedLayerIndex, editOutputs[i.o].layers[i.l].look != s else { return }
        editOutputs[i.o].layers[i.l].look = s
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
                    L("替えると、いまのショー（映像の並びや調整）は戻せません。残すときは「やめる」を押し、上の「別名で保存…」で保存してから開く。", "The current show (clips and adjustments) can't be brought back. To keep it, press Cancel and save it first."),
                    ok: L("替える", "Replace")) { return }
        notify(L("練習用の映像を用意しています…", "Preparing practice clips…"))
        guard let s = Practice.makeShow() else { notify(L("練習用の映像を開けませんでした", "Couldn't open the practice clips")); return }
        saveNow()
        receivedURL = nil
        if showFile != nil { detachShowFile(forget: false) }
        applyShow(s)
        notify(L("練習用のショーを開きました（Runway の映像 4 本、4 本目に丸いマスク）", "Opened the practice show (4 Runway clips, a round mask on the 4th)"))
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
        Binding(get: { self.selectedLayerIndex.map { self.editOutputs[$0.o].layers[$0.l][keyPath: kp] } ?? def },
                set: { v in
                    guard let i = self.selectedLayerIndex, self.editOutputs[i.o].layers[i.l][keyPath: kp] != v else { return }
                    self.editOutputs[i.o].layers[i.l][keyPath: kp] = v })
    }

    func outputBinding<T: Equatable>(_ kp: WritableKeyPath<OutputConfig, T>, _ def: T) -> Binding<T> {
        Binding(get: { self.selectedOutputConfig?[keyPath: kp] ?? def },
                set: { v in
                    guard let o = self.editOutputIndex, self.editOutputs[o][keyPath: kp] != v else { return }
                    self.editOutputs[o][keyPath: kp] = v })
    }

    func visibleBinding(_ layerID: String) -> Binding<Bool> {
        Binding(get: { self.selectedOutputConfig?.layers.first { $0.id == layerID }?.visible ?? false },
                set: { v in
                    guard let o = self.editOutputIndex,
                          let l = self.editOutputs[o].layers.firstIndex(where: { $0.id == layerID }) else { return }
                    self.editOutputs[o].layers[l].visible = v
                    // Hiding a layer keeps the selection (Akira 2026-12-05; the eye column never changes it).
                })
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
        "SyncPlayer \(AppModel.version) — \(o.name) — " + roleWord + " — \(opts.name)"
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
               !outputs.values.contains(where: { $0.covers && $0.window.frame.intersects(c.frame) }) || controlRaised {
                c.makeKeyAndOrderFront(nil)
            } else if let w = show.outputs.compactMap({ outputs[$0.id] }).first(where: { $0.covers }) {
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
               !outputs.values.contains(where: { $0.covers && $0.window.frame.intersects(c.frame) }) {
                c.makeKeyAndOrderFront(nil)
                c.makeFirstResponder(nil)      // not into a text field, so the keys are not typed there
            } else if let w = show.outputs.compactMap({ outputs[$0.id] }).first(where: { $0.covers })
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
        r.layers = { [weak self] in
            guard let self else { return [] }
            let own = self.show.outputs.first { $0.id == id }?.layers ?? []
            return own + self.cueLayerList(look: own.first?.look)
        }
        r.blend = { [weak self] in self?.show.outputs.first { $0.id == id }?.blend }
        r.frames = { [weak self] clip in self?.transport.frameSource(clip) }
        r.cutOf = { [weak self] l in self?.show.cut(of: l) }
        setupOverlay(w.picture.overlay, outputID: { id }, viewAspect: { [weak w] in w?.viewAspect ?? 16.0 / 9.0 })
        w.onBecomeKey = { [weak self] in
            if self?.selectedOutput != id { self?.selectedOutput = id }
            // The control window was raised above a full-screen output (S, or opened over it): clicking the output
            // brings the output to the front and the control window goes behind it (Akira 2026-12-07).
            if let self, self.controlRaised { self.controlRaised = false; self.refreshLevels() }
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
        // The mesh follows the Slice's outline, and the way back (Akira 2026-12-05); greyed with the reason in the tooltip.
        let blocker = meshFitBlocker
        add("メッシュを Slice の形に合わせる", "Fit Mesh to the Slice", enabled: !s0.meshFitOn && blocker == nil) { self.fitMeshToSlice(true) }
        menu.items.last?.toolTip = s0.meshFitOn ? L("すでに合わせています", "Already fitted") : (blocker ?? L("メッシュの外周の点を Slice の輪郭に並べ、内側の点を等分に並べ直す", "Puts the mesh's edge points on the Slice's outline and respreads the inside points"))
        add("合わせを解除（合わせる前の点の位置に戻す）", "Release the Fit (back to the points before it)", enabled: s0.meshFitOn) { self.fitMeshToSlice(false) }
        menu.items.last?.toolTip = s0.meshFitOn ? L("合わせる前の点とハンドルの位置に戻す", "Brings back the points and handles from before the fit") : L("いまは合わせていません", "Not fitted now")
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
        menu.addItem(.separator())
        addLayerItems(to: menu)
        return menu
    }

    /// Fit / Fill / Centre on the selected layer (one layer).
    func placeSelectedLayer(_ a: PlaceAction) {
        guard let i = selectedLayerIndex else { return }
        let l = editOutputs[i.o].layers[i.l]
        updateLook(Warp.fitted(l.look, a, viewAspect: selectedOutputAspect, videoAspect: layerAspect(l)))
    }
    /// Flip the selected layer left-right or top-bottom (its corners are swapped; again = back).
    func flipSelectedLayer(horizontal: Bool) {
        guard let i = selectedLayerIndex else { return }
        let l = editOutputs[i.o].layers[i.l]
        updateLook(Warp.flipped(l.look, horizontal: horizontal, viewAspect: selectedOutputAspect, videoAspect: layerAspect(l)))
    }

    /// The right-click menu of the selected layer on the preview (the Layers panel's menu, trimmed to what the
    /// preview can do): clear its properties, hide, duplicate, order, delete (Akira 2026-12-05).
    func makeLayerMenu() -> NSMenu? {
        guard selectedLook != nil else { return nil }
        let menu = NSMenu()
        addLayerItems(to: menu)
        return menu
    }

    private func addLayerItems(to menu: NSMenu) {
        guard let l = selectedLayerIndex.map({ editOutputs[$0.o].layers[$0.l] }) else { return }
        func add(_ jp: String, _ en: String, enabled: Bool = true, _ run: @escaping () -> Void) {
            let i = MenuAction.item(L(jp, en), key: "", run); i.isEnabled = enabled; menu.addItem(i)
        }
        func edit(_ f: @escaping (inout DisplaySettings) -> Void) { guard var s = self.selectedLook else { return }; f(&s); self.updateLook(s) }
        let clear = NSMenu()
        func addClear(_ jp: String, _ en: String, _ f: @escaping (inout DisplaySettings) -> Void) {
            clear.addItem(MenuAction.item(L(jp, en), key: "") { edit(f) })
        }
        addClear("位置・大きさ・回転", "Position, Size, Rotation") { $0.resetTransform() }
        addClear("四隅", "Corner Pin") { $0.resetCorners() }
        addClear("メッシュ", "Mesh") { $0.resetMesh() }
        addClear("変形すべて（位置・大きさ・回転・四隅・メッシュ）", "All Transform (position, size, rotation, corners, mesh)") { $0.resetTransform(); $0.resetCorners(); $0.resetMesh() }
        let clearItem = NSMenuItem(title: L("プロパティをクリア", "Clear Properties"), action: nil, keyEquivalent: "")
        clearItem.submenu = clear
        menu.addItem(clearItem)
        menu.addItem(.separator())
        add(l.visible ? "隠す" : "見せる", l.visible ? "Hide" : "Show") { self.visibleBinding(l.id).wrappedValue.toggle() }
        add("複製", "Duplicate") { self.duplicateLayer() }
        add("手前へ", "Bring Forward") { self.moveLayer(1) }
        add("奥へ", "Send Backward") { self.moveLayer(-1) }
        add("最前面へ", "Bring to Front") { self.orderLayers(toFront: true) }
        add("最背面へ", "Send to Back") { self.orderLayers(toFront: false) }
        menu.addItem(.separator())
        add("反転（左右）", "Flip Horizontal") { self.flipSelectedLayer(horizontal: true) }
        add("反転（上下）", "Flip Vertical") { self.flipSelectedLayer(horizontal: false) }
        menu.addItem(.separator())
        add("レイヤーを消す…（Footage の映像は残る）", "Delete Layer… (the Footage clip stays)") { self.layerPicks = []; self.removeLayer() }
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
        ov.layerMenu = { [weak self] in self?.makeLayerMenu() }
        ov.settings = { [weak self] in
            guard let self, let id = outputID(), id == self.selectedOutput else { return nil }
            return self.selectedLook
        }
        ov.aspects = { [weak self] in
            var video = 16.0 / 9.0
            if let self, let i = self.selectedLayerIndex { video = self.layerAspect(self.editOutputs[i.o].layers[i.l]) }
            return (viewAspect(), video)
        }
        ov.onChange = { [weak self] s in self?.updateLook(s) }
        ov.showLabels = { [weak self] in self?.showLabels ?? false }
        if preview {
            ov.handTool = { [weak self] in self?.handTool ?? false }
            // The selected layer always has its frame and points here, so it can be dragged at once
            // (Akira 2026-12-03; replaces the blue outline). Never on the projectors' windows.
            ov.alwaysTransform = true
            ov.gridOn = { [weak self] in self?.previewGrid ?? false }
            ov.gridStep = { [weak self] in (self?.gridPercent ?? 10) / 100 }
            ov.isCropping = { [weak self] in self?.isCropping ?? false }
            ov.rulersOn = { [weak self] in self?.rulersOn ?? false }
            ov.rulerLabel = { [weak self] f, vertical in
                guard let self else { return "" }
                let ext = self.selectedOutputExtent, u = self.shownUnit
                return ext.value(f, u, vertical: vertical).map { ScreenExtent.text($0, u) } ?? ""
            }
            ov.guideLines = { [weak self] in self?.currentGuides ?? Guides() }
            ov.setGuideLines = { [weak self] g in self?.setCurrentGuides(g) }
            ov.askGuideValue = { [weak self] cur, vertical in self?.askGuideValue(cur, vertical) }
            ov.overlayGuides = { [weak self] in (self?.guideCentre ?? false, self?.guideThirds ?? false, self?.guideSafe ?? false) }
            ov.snapGrid = { [weak self] in self?.snapToGrid ?? false }
            ov.snapObjects = { [weak self] in self?.snapToObjects ?? false }
            ov.otherBoxes = { [weak self] in
                guard let self, let i = self.selectedLayerIndex else { return [] }
                let va = viewAspect()
                return self.editOutputs[i.o].layers.enumerated().compactMap { (n, l) -> CGRect? in
                    n == i.l || !l.visible ? nil : self.layerBox(l, viewAspect: va)
                }
            }
        }
        ov.labels = { [weak self] in
            guard let self, let id = outputID(), let o = self.show.seats.flatMap(\.outputs).first(where: { $0.id == id }) else { return [] }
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
    func refreshInfo() {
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
        preview?.cutOverlay.needsDisplay = true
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

    /// Send one Screen to a display (0-based), or every Screen of the seat (`all`). The seat of this Mac only.
    func sendOutputs(_ ids: [String]? = nil, toDisplay d: Int) {
        guard !isViewingOtherSeat else { return }
        var n = 0
        for i in editOutputs.indices where ids == nil || ids!.contains(editOutputs[i].id) {
            if editOutputs[i].screen != d { editOutputs[i].screen = d; n += 1 }
        }
        let name = d < screenShort.count ? screenShort[d] : "Display \(d + 1)"
        notify(ids == nil ? L("すべての Screen を「\(name)」に集めました", "Gathered all screens on “\(name)”")
                          : L("Screen を「\(name)」に移しました", "Moved the screen to “\(name)”"))
        _ = n
        // Bring the moved Screens' windows to the front (the windows follow the display a moment after the change).
        let moved = ids ?? editOutputs.map(\.id)
        for delay in [0.2, 0.8] {
            DispatchQueue.main.asyncAfter(deadline: .now() + delay) { [weak self] in
                for id in moved { self?.outputs[id]?.window.orderFrontRegardless() }
            }
        }
    }

    func removeOutput() {
        guard show.outputs.count > 1, let o = selectedOutputIndex else { notify(L("Screen は 1 つ以上要ります", "At least one screen is needed")); return }
        let name = show.outputs[o].name, oid = show.outputs[o].id
        guard confirm(L("Screen「\(name)」を消しますか？", "Delete screen “\(name)”?"), L("この Screen のレイヤーと、その調整（四隅・メッシュなど）も消えます（⌘Z で戻せます）。", "Its layers and their adjustments (corners, mesh…) are deleted too (⌘Z brings them back)."), ok: L("消す", "Delete"), skip: .output),
              show.outputs.count > 1, let o2 = show.outputs.firstIndex(where: { $0.id == oid }) else { return }
        guard isMaster else { askMasterSeat("odel", seat: oid, what: L("Screen「\(name)」を消す", "delete screen “\(name)”")); return }
        show.outputs.remove(at: o2)
        notify(L("Screen「\(name)」を消しました", "Deleted screen “\(name)”"))
    }
    /// Delete a screen wherever it is (a follower's request, already confirmed there).
    func deleteOutputAnywhere(_ oid: String) {
        guard let si = show.seats.firstIndex(where: { $0.outputs.contains { $0.id == oid } }), show.seats[si].outputs.count > 1 else { return }
        show.seats[si].outputs.removeAll { $0.id == oid }
        notify(L("Screen を消しました（フォロワーの頼み）", "Deleted a screen (asked by a follower)"))
    }
    /// Several Screens at once. A follower asks the master one by one (it takes one request at a time).
    private func eachAsked(_ ids: [String], _ f: @escaping (String) -> Void) {
        if isMaster { ids.forEach(f); return }
        for (i, id) in ids.enumerated() { DispatchQueue.main.asyncAfter(deadline: .now() + Double(i) * 1.5) { f(id) } }
    }
    func setOutputsHidden(_ ids: [String], _ on: Bool) {
        guard !isViewingOtherSeat else { return }
        for i in editOutputs.indices where ids.contains(editOutputs[i].id) && editOutputs[i].hidden != on { editOutputs[i].hidden = on }
    }
    func setOutputsFullscreen(_ ids: [String], _ on: Bool) {
        guard !isViewingOtherSeat else { return }
        for i in editOutputs.indices where ids.contains(editOutputs[i].id) && editOutputs[i].fullscreen != on { editOutputs[i].fullscreen = on }
        if on { for id in ids { outputs[id]?.window.orderFrontRegardless() } }
    }
    func moveOutputs(_ ids: [String], toSeat seatID: String) { eachAsked(ids) { [weak self] in self?.moveOutput($0, toSeat: seatID) } }
    func duplicateOutputs(_ ids: [String], toSeat seatID: String? = nil) { eachAsked(ids) { [weak self] in self?.duplicateOutput($0, toSeat: seatID) } }
    func removeOutputs(_ ids: [String]) {
        guard ids.count > 1 else { if let id = ids.first { selectedOutput = id; removeOutput() }; return }
        guard !isViewingOtherSeat else { return }
        guard show.outputs.count - ids.count >= 1 else { notify(L("Screen は 1 つ以上要ります", "At least one screen is needed")); return }
        guard confirm(L("Screen \(ids.count) つを消しますか？", "Delete \(ids.count) screens?"),
                      L("これらの Screen のレイヤーと、その調整（四隅・メッシュなど）も消えます（⌘Z で戻せます）。", "Their layers and adjustments (corners, mesh…) are deleted too (⌘Z brings them back)."),
                      ok: L("消す", "Delete"), skip: .output) else { return }
        if isMaster {
            show.outputs.removeAll { ids.contains($0.id) }
            notify(L("Screen を \(ids.count) つ消しました", "Deleted \(ids.count) screens"))
        } else {
            eachAsked(ids) { [weak self] in self?.askMasterSeat("odel", seat: $0, what: L("Screen を消す", "delete a screen")) }
        }
    }
    /// Rename a screen; a follower asks the master.
    func renameOutput(_ oid: String, _ name: String) {
        let t = name.trimmingCharacters(in: .whitespaces)
        guard !t.isEmpty else { return }
        guard isMaster else { askMasterSeat("orn", seat: oid, arg: t, what: L("Screen を「\(t)」に改名", "rename a screen to “\(t)”")); return }
        guard let si = show.seats.firstIndex(where: { $0.outputs.contains { $0.id == oid } }),
              let i = show.seats[si].outputs.firstIndex(where: { $0.id == oid }), show.seats[si].outputs[i].name != t else { return }
        show.seats[si].outputs[i].name = t
    }

    func selectNextOutput() {
        guard !show.outputs.isEmpty else { return }
        let i = ((selectedOutputIndex ?? -1) + 1) % show.outputs.count
        selectedOutput = show.outputs[i].id
        notify(L("Screen: \(show.outputs[i].name)", "Screen: \(show.outputs[i].name)"))
    }

    /// Every Screen of the seat shown here full screen at once, or all back to windows. Screens that share one display
    /// keep only the last full-screen one (the existing rule), so say which displays have none.
    var allFullscreen: Bool { !editOutputs.isEmpty && editOutputs.allSatisfy(\.fullscreen) }
    func setAllFullscreen(_ on: Bool) {
        guard !isViewingOtherSeat else { return }
        for i in editOutputs.indices where editOutputs[i].fullscreen != on { editOutputs[i].fullscreen = on }
        notify(on ? L("すべての Screen を全画面にしました（同じディスプレイの Screen は最後の 1 つだけ）", "All screens are full screen (of screens on one display only the last stays)")
                  : L("すべての Screen の全画面を戻しました", "All screens are back in windows"))
        for delay in [0.2, 0.8] {
            DispatchQueue.main.asyncAfter(deadline: .now() + delay) { [weak self] in
                guard let self else { return }
                for o in self.show.outputs where o.fullscreen { self.outputs[o.id]?.window.orderFrontRegardless() }
            }
        }
    }

    /// Full Screen of one Screen (its row button); the F key keeps toggling the selected one.
    func setOutputFullscreen(_ id: String, _ on: Bool) {
        guard !isViewingOtherSeat, let i = editOutputs.firstIndex(where: { $0.id == id }) else { return }
        editOutputs[i].fullscreen = on
        if on { outputs[id]?.window.makeKeyAndOrderFront(nil) }
    }

    /// Hide or show one Screen's window (the eye in the Screens list); saved with the show.
    func setOutputHidden(_ id: String, _ on: Bool) {
        guard !isViewingOtherSeat, let i = editOutputs.firstIndex(where: { $0.id == id }) else { return }
        editOutputs[i].hidden = on
    }
    var allHidden: Bool { !editOutputs.isEmpty && editOutputs.allSatisfy(\.hidden) }
    func setAllHidden(_ on: Bool) {
        guard !isViewingOtherSeat else { return }
        for i in editOutputs.indices where editOutputs[i].hidden != on { editOutputs[i].hidden = on }
        notify(on ? L("すべての Screen の窓を隠しました（再生は続いています）", "All screen windows are hidden (playback goes on)") : L("すべての Screen の窓を出しました", "All screen windows are shown"))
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

    /// A new layer in front, showing the given movie (default: the selected Footage movie, else the first).
    func addLayer(clip: String? = nil) {
        guard let o = editOutputIndex,
              let c = show.clip(clip ?? selectedClip ?? "") ?? show.clips.first else { return }
        let l = Layer(clipID: c.id)
        editOutputs[o].layers.append(l)
        selectedLayer = l.id
    }

    /// One new layer per movie, in the Footage list's order (the last one ends up in front and selected).
    func addLayers(clips ids: Set<String>) {
        guard let o = editOutputIndex else { return }
        let order = clipsInListOrder.map(\.id).filter { ids.contains($0) }
        var last: String?
        for id in order {
            let l = Layer(clipID: id)
            editOutputs[o].layers.append(l)
            last = l.id
        }
        if let last { layerPicks = []; selectedLayer = last }
        if order.count > 1 { notify(L("\(order.count) 本を新しいレイヤーにしました", "Added \(order.count) layers")) }
    }

    /// Movies dragged from Footage onto the preview: a new Layer each on the Screen shown, at the drop point
    /// (Akira 2026-12-07). Dragging a picked movie takes all the picked ones. `at` is the offset from the picture's
    /// centre in Screen widths / heights (kept inside the picture so the layer cannot be dropped out of reach).
    @discardableResult
    func dropClipsOnPreview(_ ids: [String], at: CGPoint) -> Bool {
        guard let o = editOutputIndex else { return false }
        var set = Set(ids.filter { show.clip($0) != nil })
        guard !set.isEmpty else { return false }
        if set.count == 1, let one = set.first, clipPicks.contains(one) { set = clipPicks }
        let order = clipsInListOrder.map(\.id).filter { set.contains($0) }
        let x = min(max(Double(at.x), -0.5), 0.5), y = min(max(Double(at.y), -0.5), 0.5)
        var last: String?
        for id in order {
            var l = Layer(clipID: id)
            l.look.posX = x; l.look.posY = y
            editOutputs[o].layers.append(l)
            last = l.id
        }
        guard let last else { return false }
        layerPicks = []; selectedLayer = last
        notify(order.count > 1 ? L("\(order.count) 本を新しいレイヤーにしました", "Added \(order.count) layers")
                               : L("レイヤーを足しました: \(clipName(order[0]))", "Added a layer: \(clipName(order[0]))"))
        return true
    }

    /// Deletes the picked layers (or the selected one), asking first.
    /// Lock / unlock layers in the Preview (the lock column in Layers, ⌘L, ⌥⌘L). A locked layer is not picked,
    /// moved or deleted in the Preview; the Layers list still picks it.
    func setLayersLocked(_ ids: Set<String>, _ locked: Bool) {
        guard let o = editOutputIndex else { return }
        var cfg = editOutputs[o]
        for i in cfg.layers.indices where ids.contains(cfg.layers[i].id) { cfg.layers[i].locked = locked ? true : nil }
        if cfg != editOutputs[o] { editOutputs[o] = cfg; redrawOverlays() }
    }
    /// ⌘L: lock the picked layers (all unlocked → locked; if every one is locked already → unlock them).
    func toggleLockOfPicked() {
        guard let o = editOutputIndex else { return }
        let ids = layerPicks.isEmpty ? Set([selectedLayer].compactMap { $0 }) : layerPicks
        let mine = editOutputs[o].layers.filter { ids.contains($0.id) }
        guard !mine.isEmpty else { return }
        setLayersLocked(Set(mine.map(\.id)), !mine.allSatisfy(\.isLocked))
    }
    /// ⌥⌘L: unlock every layer of this Screen.
    func unlockAllLayers() {
        guard let o = editOutputIndex else { return }
        setLayersLocked(Set(editOutputs[o].layers.map(\.id)), false)
    }

    func removeLayer() {
        guard let o = editOutputIndex else { return }
        let oid = editOutputs[o].id
        let picked = layerPicks.isEmpty ? Set([selectedLayer].compactMap { $0 }) : layerPicks
        // Locked layers are not deleted (unlock them first).
        let gone = editOutputs[o].layers.filter { picked.contains($0.id) && !$0.isLocked }
        if gone.isEmpty, !picked.isEmpty, editOutputs[o].layers.contains(where: { picked.contains($0.id) }) {
            notify(L("ロック中のレイヤーは消せません（鍵を外してください）", "Locked layers cannot be deleted (unlock them first)"))
            return
        }
        let ids = Set(gone.map(\.id))
        guard !gone.isEmpty else { return }
        let title = gone.count == 1
            ? L("レイヤー「\(gone[0].name ?? clipName(gone[0].clipID))」を消しますか？", "Delete layer “\(gone[0].name ?? clipName(gone[0].clipID))”?")
            : L("レイヤー \(gone.count) つを消しますか？", "Delete \(gone.count) layers?")
        guard confirm(title, L("調整（位置・四隅・メッシュ・マスクなど）も消えます。Slice もレイヤーと一緒に消えます（⌘Z で戻せます）。映像のファイルは消えません。", "Their adjustments (transform, corners, mesh, mask…) go too, and so does the layer's Slice (⌘Z brings them back). Movie files are kept."), ok: L("消す", "Delete"), skip: .layer),
              let o2 = editOutputs.firstIndex(where: { $0.id == oid }) else { return }
        var after = show
        withEdit(&after) { $0[o2].layers.removeAll { ids.contains($0.id) } }
        // A deleted layer takes its Cut with it (the Cut is the layer's own; Akira 2026-12-05), so a layer
        // added from Footage again starts clean. One change, so one ⌘Z brings the layers and their Cuts back.
        if let k = selectedCut, gone.contains(where: { $0.cut?.id == k }) { selectedCut = nil }
        show = after
        layerPicks = []
        rearmLayerKeys()
        // The loop followed this layer's clip and no layer shows it any more: stop following, keep
        // the length as a typed one (nothing of the setting is left behind in the show).
        if let lc = show.loopClip, gone.contains(where: { $0.clipID == lc }),
           !show.seats.contains(where: { $0.outputs.contains { $0.layers.contains { $0.clipID == lc } } }) {
            var s = show; s.loopClip = nil; show = s
        }
    }

    /// After a delete the selection moves to another row by itself: Delete (and ↑ ↓) must keep working on
    /// it without another click (Akira 2026-12-04).
    private func rearmLayerKeys() {
        guard selectedLayer != nil || !(selectedOutputConfig?.layers.isEmpty ?? true) else { return }
        deleteTarget = { [weak self] in self?.removeLayer() }
        arrowTarget = { [weak self] d in self?.stepLayerRow(d) }
    }
    private func rearmClipKeys() {
        guard !show.clips.isEmpty else { return }
        deleteTarget = { [weak self] in self?.removeSelectedClips() }
        arrowTarget = { [weak self] d in self?.stepClipRow(d) }
    }

    /// A copy of the selected layer just in front of it (like ⌘D in After Effects).
    func duplicateLayer() { duplicateLayers(layerPicks.isEmpty ? Set([selectedLayer].compactMap { $0 }) : layerPicks) }

    /// Copies the layers (the picked ones, in front of each original), each with its own Cut and Slice so it can be
    /// edited on its own; the copies end up picked. Used by the menu and by ⌘C ⌘V (Akira 2026-12-05).
    func duplicateLayers(_ ids: Set<String>) {
        guard let o = editOutputIndex else { return }
        var s = show
        var made: [String] = []
        var taken = Set(s.seats.flatMap(\.outputs).flatMap(\.layers).compactMap { $0.cut?.id })
        func freshCutID() -> String {
            var n = 1
            while taken.contains("k\(n)") { n += 1 }
            taken.insert("k\(n)")
            return "k\(n)"
        }
        withEdit(&s) { outs in
            var layers: [Layer] = []
            for old in outs[o].layers {
                layers.append(old)
                guard ids.contains(old.id) else { continue }
                var l = old
                l.id = UUID().uuidString
                // The copy has its own copy of the Cut (Akira 2026-12-04).
                if var k = l.cut { k.id = freshCutID(); l.cut = k }
                layers.append(l)
                made.append(l.id)
            }
            outs[o].layers = layers
        }
        guard !made.isEmpty else { return }
        show = s
        layerDeselected = false
        selectedLayerFolder = nil
        layerPicks = made.count > 1 ? Set(made) : []
        selectedLayer = made.last
    }

    /// ⌘C in the Layers list remembers the picked layers; ⌘V puts copies of them in front of the originals.
    var copiedLayers: Set<String> = []
    /// The Layers list was the last list clicked (so ⌘C / ⌘V mean layers there, and text elsewhere).
    var layerListActive = false
    /// The last list clicked was the Screens list (⌘A there picks every Screen).
    var screenListActive = false
    /// ⌘C in Footage copies the picked movies; ⌘V in Layers then adds each as a new layer (Adobe: copy from the project, paste into the timeline).
    var copiedClips: Set<String> = []
    var copiedClipsLast = false
    func copyClips() {
        let ids = clipPicks.isEmpty ? Set([selectedClip].compactMap { $0 }) : clipPicks
        guard !ids.isEmpty else { return }
        copiedClips = ids; copiedClipsLast = true
        notify(L("映像 \(ids.count) 本をコピーしました（Layers で ⌘V すると新しいレイヤーになる）", "Copied \(ids.count) clip(s) (⌘V in Layers adds them as new layers)"))
    }
    /// ⌘V in Footage: movie files copied in Finder are read in (a file already there is not added twice).
    @discardableResult
    func pasteFilesIntoFootage() -> Bool {
        let types = [UTType.movie, .video, .quickTimeMovie, .mpeg4Movie]
        let urls = (NSPasteboard.general.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL] ?? [])
            .filter { u in (UTType(filenameExtension: u.pathExtension)).map { t in types.contains { t.conforms(to: $0) } } ?? false }
        guard !urls.isEmpty else { return false }
        var s = show
        for u in urls { _ = s.clipReusing(path: u.path) }
        show = s
        learned("added")
        notify(L("映像を Footage に \(urls.count) つ足しました", "Added \(urls.count) clip(s) to Footage"))
        return true
    }
    func copyLayers() {
        copiedClipsLast = false
        let ids = layerPicks.isEmpty ? Set([selectedLayer].compactMap { $0 }) : layerPicks
        guard !ids.isEmpty else { return }
        copiedLayers = ids
    }
    func pasteLayers() {
        if copiedClipsLast {
            let have = Set(show.clips.map(\.id))
            let ids = copiedClips.intersection(have)
            if !ids.isEmpty { addLayers(clips: ids); return }
        }
        let have = Set(editOutputs.flatMap { $0.layers.map(\.id) })
        let ids = copiedLayers.intersection(have)
        duplicateLayers(ids.isEmpty ? (layerPicks.isEmpty ? Set([selectedLayer].compactMap { $0 }) : layerPicks) : ids)
    }

    /// A click on a list row, like Finder: a plain click picks one row, ⌘ adds or takes away a
    /// row, ⇧ picks the rows between the last clicked and this one. `order` is the list's order.
    /// One click reaches here from the row and from its name; the second call is ignored.
    func clickLayerRow(_ id: String, order: [String]) {
        screenListActive = false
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
    /// The Screens the Screens list acts on: the picked ones (two or more), else the selected one.
    var pickedOutputs: [String] {
        let ids = viewSeatOutputs.map(\.id)
        let p = outputPicks.filter { ids.contains($0) }
        if p.count > 1 { return ids.filter { p.contains($0) } }
        return selectedOutput.map { [$0] } ?? []
    }
    /// A click on a Screen row: ⌘ adds / removes it, ⇧ picks the range, a plain click picks it alone (and leaves no Layer selected).
    func clickScreenRow(_ id: String) {
        screenListActive = true
        let order = viewSeatOutputs.map(\.id)
        guard let r = Self.click(id, focus: selectedOutput, picks: outputPicks, order: order, last: &lastRowClick) else { return }
        let changed = r.focus != selectedOutput
        if changed { selectedOutput = r.focus; deselectLayers() }
        outputPicks = r.picks
    }
    /// ⌘A in the Screens list: every Screen of the shown seat is picked.
    func selectAllScreens() {
        let ids = viewSeatOutputs.map(\.id)
        guard !ids.isEmpty else { return }
        screenListActive = true
        let f = selectedOutput.flatMap { ids.contains($0) ? $0 : nil } ?? ids[0]
        if selectedOutput != f { selectedOutput = f }
        outputPicks = ids.count > 1 ? Set(ids) : []
    }
    /// Drag a box over the Screens list: the rows it touches are picked (⇧ / ⌘ keep the ones already picked).
    func pickScreens(_ hit: [String]) {
        screenListActive = true
        let ordered = viewSeatOutputs.map(\.id).filter { hit.contains($0) }
        guard let f = ordered.first else { return }
        if selectedOutput != f { selectedOutput = f; deselectLayers() }
        outputPicks = ordered.count > 1 ? Set(ordered) : []
    }
    func clickClipRow(_ id: String) {
        screenListActive = false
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
    /// ⇧ ↑ ↓ extends the picked rows from where the extension began (Finder / Premiere): the first row and the moving end.
    var extendAnchor: String?
    var extendCursor: String?
    /// Return on the picked layer asks the Layers list to start renaming it (the list's field lives in the view).
    @Published var layerRenameRequest: String?

    // MARK: list keys (⌘A, Esc, Return, ⇧ ↑ ↓; Akira 2026-12-07: "通常考えられる操作はすべて")

    /// ⌘A in a list: every row of the list that has the keyboard (Layers of the shown Screen, or all Footage rows).
    func selectAllRows(layers: Bool) {
        if layers {
            let ids = layersInListOrder.map(\.id)
            guard !ids.isEmpty else { return }
            rowClicking = true; defer { rowClicking = false }
            selectedLayerFolder = nil
            layerListActive = true
            if selectedLayer == nil || !ids.contains(selectedLayer!) { selectedLayer = ids[0] }
            layerPicks = ids.count > 1 ? Set(ids) : []
        } else {
            let ids = clipsInListOrder.map(\.id)
            guard !ids.isEmpty else { return }
            layerListActive = false
            if selectedClip == nil || !ids.contains(selectedClip!) { selectedClip = ids[0] }
            clipPicks = ids.count > 1 ? Set(ids) : []
        }
        extendAnchor = nil; extendCursor = nil
    }

    /// Esc in a list: nothing picked (the list keeps the keyboard for nothing, so Delete does nothing).
    func deselectRows(layers: Bool) {
        if layers { deselectLayers() } else { selectedClip = nil; clipPicks = [] }
        extendAnchor = nil; extendCursor = nil
        deleteTarget = nil
    }

    /// ⇧ ↑ ↓: the picked rows grow or shrink from the row where the extension began.
    func extendRows(layers: Bool, _ d: Int) {
        let order = layers ? layersInListOrder.map(\.id) : clipsInListOrder.map(\.id)
        let focus = layers ? selectedLayer : selectedClip
        let picks = layers ? layerPicks : clipPicks
        if picks.isEmpty || extendAnchor == nil || extendCursor == nil || !order.contains(extendAnchor!) || !order.contains(extendCursor!) {
            extendAnchor = focus; extendCursor = focus
        }
        guard let an = extendAnchor, let cu = extendCursor, let a = order.firstIndex(of: an), let c = order.firstIndex(of: cu) else { return }
        let n = min(max(c + d, 0), order.count - 1)
        let r = Set(order[min(a, n)...max(a, n)])
        extendCursor = order[n]
        if layers {
            rowClicking = true; defer { rowClicking = false }
            if selectedLayer != an { selectedLayer = an }
            layerPicks = r.count > 1 ? r : []
        } else {
            if selectedClip != an { selectedClip = an }
            clipPicks = r.count > 1 ? r : []
        }
    }

    /// Move the selected layer toward the front (+1) or back (-1).
    func moveLayer(_ d: Int) {
        guard let i = selectedLayerIndex else { return }
        var cfg = editOutputs[i.o]
        if cfg.stepLayer(at: i.l, by: d) == .atFolderEdge {
            // A layer at the edge of its own folder cannot step out of it by the arrows.
            notify(L("フォルダの端です。出すには右クリックの「フォルダから出す」", "At the edge of its folder. Use right-click “Take Out of Folder” to leave it"))
            return
        }
        if cfg != editOutputs[i.o] { editOutputs[i.o] = cfg }
    }

    /// The layers the order keys act on: the picked ones, else the selected one.
    var orderTargets: Set<String> { layerPicks.isEmpty ? Set([selectedLayer].compactMap { $0 }) : layerPicks }

    /// ⌘] / ⌘[ (one step) and ⇧⌘] / ⇧⌘[ (front / back) on the picked layers.
    func orderLayers(step d: Int? = nil, toFront: Bool? = nil) {
        guard let o = editOutputIndex else { return }
        let ids = orderTargets
        guard !ids.isEmpty else { return }
        var cfg = editOutputs[o]
        if let d { cfg.stepLayers(ids, by: d) } else if let toFront { cfg.sendLayers(ids, toFront: toFront) }
        if cfg != editOutputs[o] { editOutputs[o] = cfg }
    }

    /// Drag in the layer list. The list shows the layers front first (reversed), so the offsets
    /// are in that order.
    func moveLayers(fromDisplayed src: IndexSet, toDisplayed dst: Int) {
        guard let o = selectedOutputConfig.flatMap({ c in editOutputs.firstIndex { $0.id == c.id } }) else { return }
        var shown = Array(editOutputs[o].layers.reversed())
        shown.move(fromOffsets: src, toOffset: dst)
        let layers = Array(shown.reversed())
        if layers.map(\.id) != editOutputs[o].layers.map(\.id) { editOutputs[o].layers = layers }
    }

    /// The Layers row being dragged (set when the grip is grabbed, cleared on drop).
    @Published var draggingLayer: String?

    /// Drop of a dragged Layers row: it goes above (below = false) or below the row it was dropped
    /// on, in the shown order (front first).
    func moveLayer(_ id: String, toRowOf target: String, below: Bool) {
        guard let o = editOutputIndex else { return }
        var cfg = editOutputs[o]
        cfg.dropLayer(id, onto: target, below: below)
        DnDLog.w("moveLayer \(id) onto \(target) below=\(below) shown=\(cfg.layers.reversed().map(\.id))")
        if cfg != editOutputs[o] { editOutputs[o] = cfg }
    }

    /// The Layers rows' frames in the window (set from the list), and the state an eye drag is setting.
    var layerRowFrames: [String: CGRect] = [:]
    var clipRowFrames: [String: CGRect] = [:]
    /// The rubber band being dragged from the empty part of Layers / Footage (window coordinates), and which list.
    struct Band: Equatable { var layers: Bool; var rect: CGRect }
    @Published var band: Band?
    private var bandBase: Set<String> = []
    private var bandStarted = false
    private var lastBandHit: [String]?

    /// Drag from the empty part of a list: the rows the box touches get picked. ⇧ or ⌘ adds to what was picked.
    func bandSelect(layers: Bool, rect: CGRect, started: Bool) {
        if started || !bandStarted {
            bandStarted = true
            let flags = NSEvent.modifierFlags
            let add = flags.contains(.shift) || flags.contains(.command)
            let cur: Set<String> = layers
                ? (layerPicks.isEmpty ? Set([selectedLayer].compactMap { $0 }) : layerPicks)
                : (clipPicks.isEmpty ? Set([selectedClip].compactMap { $0 }) : clipPicks)
            bandBase = add ? cur : []
        }
        // A move event with no button down: the end was missed, so stop here.
        if NSEvent.pressedMouseButtons & 1 == 0 { bandEnd(); return }
        armBandEnd()
        band = Band(layers: layers, rect: rect)
        applyBandHit(layers: layers, rect: rect)
    }

    /// The rows the box touches become the picks (the part of `bandSelect` that tests can run without a mouse).
    func applyBandHit(layers: Bool, rect: CGRect) {
        layerListActive = layers
        let frames = layers ? layerRowFrames : clipRowFrames
        let hit = Set(frames.filter { $0.value.intersects(rect) }.map(\.key)).union(bandBase)
        let order = layers ? layersInListOrder.map(\.id) : clipsInListOrder.map(\.id)
        let ordered = order.filter { hit.contains($0) }
        // Only when the rows under the box change (every mouse move used to redo the selection and the overlays).
        if lastBandHit == ordered { return }
        lastBandHit = ordered
        if layers {
            selectedLayerFolder = nil
            if let f = ordered.first {
                layerDeselected = false
                // selectedLayer's didSet clears layerPicks unless a list click is under way (rowClicking): that
                // made the box pick only one layer while Footage, which has no such rule, picked all (Akira 2026-12-05).
                rowClicking = true; defer { rowClicking = false }
                if selectedLayer != f { selectedLayer = f }
                layerPicks = ordered.count > 1 ? Set(ordered) : []
            } else { deselectLayers() }
            deleteTarget = { [weak self] in self?.removeLayer() }
            arrowTarget = { [weak self] d in self?.stepLayerRow(d) }
        } else {
            clipPicks = ordered.count > 1 ? Set(ordered) : []
            selectedClip = ordered.first
            deleteTarget = { [weak self] in self?.removeSelectedClips() }
            arrowTarget = { [weak self] d in self?.stepClipRow(d) }
        }
    }
    private var bandMonitor: Any?
    private var bandResign: NSObjectProtocol?
    /// The box must never stay on screen: SwiftUI does not send "ended" when AppKit takes the drag over (a row drag,
    /// a file drop, the window losing focus), so the mouse-up, Esc and the window losing focus end it here too
    /// (Akira 2026-12-05: the orange box stayed and the list felt frozen).
    private func armBandEnd() {
        guard bandMonitor == nil else { return }
        bandMonitor = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseUp, .keyDown, .rightMouseDown]) { [weak self] e in
            if e.type != .keyDown || e.keyCode == 53 { DispatchQueue.main.async { self?.bandEnd() } }
            return e
        }
        bandResign = NotificationCenter.default.addObserver(forName: NSWindow.didResignKeyNotification, object: nil, queue: .main) { [weak self] _ in
            self?.bandEnd()
        }
    }
    func bandEnd() {
        band = nil; bandStarted = false; lastBandHit = nil
        if let m = bandMonitor { NSEvent.removeMonitor(m); bandMonitor = nil }
        if let r = bandResign { NotificationCenter.default.removeObserver(r); bandResign = nil }
    }

    var eyeDragTarget: Bool?
    var lastEyeAt = Date.distantPast
    /// ⌥-click on an eye (After Effects' Solo): only that layer is shown; ⌥-click on it again brings back what was shown.
    /// While playing, a window asks first (the Screens change at once).
    var soloBackup: (output: String, layer: String, before: [String: Bool])?
    var eyeSolo = false
    func toggleSolo(_ id: String) {
        guard let o = editOutputIndex else { return }
        if showPlaying, !confirm(L("このレイヤーだけを見せますか？", "Show only this layer?"),
                             L("再生中です。ほかのレイヤーは Screen から消えます（もう一度 ⌥ で目を押すと元に戻ります）。", "It is playing. The other layers disappear from the Screens (⌥-click the eye again to bring them back)."),
                             ok: L("見せる", "Show Only This")) { return }
        var cfg = editOutputs[o]
        if let b = soloBackup, b.output == cfg.id {
            if b.layer == id { cfg.restoreVisibility(b.before); soloBackup = nil }
            else { cfg.showOnly(id); soloBackup = (b.output, id, b.before) }
        } else {
            let before = cfg.visibilityMap
            cfg.showOnly(id)
            soloBackup = (cfg.id, id, before)
        }
        if cfg != editOutputs[o] { editOutputs[o] = cfg }
    }

    /// An eye pressed and dragged: the layer row under the pointer gets the state (the first row's new one).
    func setLayerVisible(atGlobalY y: CGFloat, to visible: Bool, fallback: String) {
        let id = layerRowFrames.first { $0.value.minY <= y && y < $0.value.maxY }?.key ?? fallback
        let b = visibleBinding(id)
        if b.wrappedValue != visible { b.wrappedValue = visible }
    }

    /// Layers dragged to just above a folder, outside it.
    func moveLayersAboveFolder(_ ids: Set<String>, _ fid: String) {
        guard let o = editOutputIndex else { return }
        let shown = Array(editOutputs[o].layers.reversed())
        guard let i0 = shown.firstIndex(where: { $0.folder == fid }) else { return }
        let moving = shown.filter { ids.contains($0.id) }
        var rest = shown.filter { !ids.contains($0.id) }
        let at = min(max(i0 - shown[..<i0].filter { ids.contains($0.id) }.count, 0), rest.count)
        rest.insert(contentsOf: moving, at: at)
        editOutputs[o].layers = Array(rest.reversed())
        moveLayers(ids, toFolder: nil)
    }
    /// Layers dragged below the last row: the very back, outside folders.
    func moveLayersToBack(_ ids: Set<String>) {
        guard let o = editOutputIndex else { return }
        let shown = Array(editOutputs[o].layers.reversed())
        let rest = shown.filter { !ids.contains($0.id) } + shown.filter { ids.contains($0.id) }
        editOutputs[o].layers = Array(rest.reversed())
        moveLayers(ids, toFolder: nil)
    }
    func moveFolderToBack(_ fid: String) {
        guard let o = editOutputIndex else { return }
        let shown = Array(editOutputs[o].layers.reversed())
        let rest = shown.filter { $0.folder != fid } + shown.filter { $0.folder == fid }
        editOutputs[o].layers = Array(rest.reversed())
    }

    /// A dragged folder: all its layers move together to above (or below) the row dropped on.
    func moveFolder(_ fid: String, toRowOf target: String, below: Bool) {
        guard let o = editOutputIndex else { return }
        var cfg = editOutputs[o]
        cfg.dropFolder(fid, onto: target, below: below)
        if cfg != editOutputs[o] { editOutputs[o] = cfg }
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

    /// The # shown for each Layers row, from the front: 1, 2, …; folders count like layers and number
    /// their layers 1.1, 1.2, … (key: the layer id, or "folder:<id>"). Independent of open / closed.
    var layerNumbering: [String: String] {
        guard let cfg = selectedOutputConfig else { return [:] }
        let shown = Array(cfg.layers.reversed())
        var map: [String: String] = [:]
        var n = 0
        for f in cfg.layerFolders where !shown.contains(where: { $0.folder == f.id }) { n += 1; map["folder:" + f.id] = "\(n)" }
        var inFolder: [String: (Int, Int)] = [:]
        for l in shown {
            if let fid = l.folder, cfg.layerFolders.contains(where: { $0.id == fid }) {
                if inFolder[fid] == nil { n += 1; inFolder[fid] = (n, 0); map["folder:" + fid] = "\(n)" }
                let k = inFolder[fid]!
                inFolder[fid] = (k.0, k.1 + 1)
                map[l.id] = "\(k.0).\(k.1 + 1)"
            } else { n += 1; map[l.id] = "\(n)" }
        }
        return map
    }

    private func editLayerFolders(_ f: (inout OutputConfig) -> Void) {
        guard let o = editOutputIndex else { return }
        var cfg = editOutputs[o]
        f(&cfg)
        cfg.regroupLayers()
        if cfg != editOutputs[o] { editOutputs[o] = cfg }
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
        if let c = selectedLayerIndex.flatMap({ show.clip(editOutputs[$0.o].layers[$0.l].clipID) }) { notify(L("レイヤー: \(c.name)", "Layer: \(c.name)")) }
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
        // Footage is the show's shelf: a movie read in lands there only. It goes on a Layer when Akira puts it there
        // (drag, right-click "Add as New Layer"), never by itself (Akira 2026-12-06).
        var s = show
        for u in urls { _ = s.clipReusing(path: u.path) }   // the same file is in Footage once
        show = s
        learned("added")
        notify(L("映像を Footage に \(urls.count) つ足しました（Layers へは、右クリックの「新しいレイヤーに出す」かドラッグで）", "Added \(urls.count) clip(s) to Footage (put them in Layers with right-click “Add as New Layer” or by dragging)"))
    }

    /// How many sample movies the app carries (0 when they can't be found, the button is then hidden).
    var sampleCount: Int { Practice.sampleNames().count }

    /// Footage gets the sample movies bundled with the app (Akira 2026-12-07: a button in the empty Footage of a new
    /// show). They go on the shelf only, like any movie added; the same file is in Footage once.
    func addSampleClips() {
        let paths = Practice.installSamples()
        guard !paths.isEmpty else {
            notify(L("同封のサンプル映像が見つかりません", "The bundled sample movies were not found"))
            return
        }
        var s = show
        for p in paths { _ = s.clipReusing(path: p) }
        if s != show { show = s }
        learned("added")
        notify(L("サンプル映像を Footage に \(paths.count) つ足しました", "Added \(paths.count) sample clip(s) to Footage"))
    }

    /// Show a different movie on one layer (from the layer list's movie chooser or a drop).
    func setLayerClip(_ layerID: String, _ clipID: String) {
        guard show.clip(clipID) != nil else { return }
        // Only the source changes; every property stays, the layer's Cut too (Akira 2026-12-05).
        var s = show
        guard s.replaceLayerClip(layerID, with: clipID), s != show else { return }
        show = s
        let shown = s.seats.flatMap(\.outputs).flatMap(\.layers).first(where: { $0.id == layerID })?.clipID ?? clipID
        notify(L("レイヤーの映像: \(clipName(shown))", "Layer clip: \(clipName(shown))"))
    }

    /// Add movies from files and show the first one on a layer.
    func addClipsForLayer(_ layerID: String) {
        let urls = pickMovies(message: L("このレイヤーに出す映像を選んでください", "Choose the clip for this layer"), multiple: false)
        guard let u = urls.first else { return }
        var s = show
        let cid = s.clipReusing(path: u.path)   // the same file is in Footage once
        s.replaceLayerClip(layerID, with: cid)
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
        // Footage may end up empty: a show needs no movie (Akira 2026-12-06); the Screens stay and play black.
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
        rearmClipKeys()
    }

    /// What the footage library shows for the selected clip (like the top of After Effects' Project
    /// panel): size, frame rate, length, codec, sound, file size. Read once per file, in the background.
    struct ClipInfo: Equatable {
        var width = 0, height = 0
        var fps = 0.0, seconds = 0.0
        var codec = "", audio = false, bytes: Int64 = 0
        /// AVFoundation says this Mac cannot decode the video track (e.g. H.264 4:4:4 or 10-bit on an older
        /// Intel Mac, whose hardware decoder lacks it). The file is fine; the format is not playable here.
        var undecodable = false
        /// One property a line, name and value (Akira 2026-11-26: "改行してわかりやすく").
        var rows: [(String, String)] {
            if width == 0 && seconds == 0 { return [(L("状態", "Status"), L("読めない（形式かファイルを確かめる）", "Can't read (check the format or file)"))] }
            var p: [(String, String)] = []
            if undecodable {
                p.append((L("状態", "Status"), L("この Mac では再生できない形式（古い Mac は 4:4:4・10 ビットの H.264 などを復号できない）。4:2:0 の H.264 に変換する",
                                               "This Mac can't decode this format (older Macs can't decode H.264 4:4:4 or 10-bit). Convert it to 4:2:0 H.264")))
            }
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
                    if let ok = try? await v.load(.isDecodable), !ok { i.undecodable = true }
                    if let f = (try? await v.load(.formatDescriptions))?.first {
                        let name = Self.codecName(CMFormatDescriptionGetMediaSubType(f))
                        let detail = Self.formatDetail(f)
                        i.codec = detail.isEmpty ? name : name + " · " + detail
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

    /// Chroma subsampling and bit depth read from the file's own codec record (avcC / hvcC), e.g. "4:2:0 8-bit".
    /// Shown in the footage info so a movie that older Macs cannot decode (4:4:4, 10-bit) is visible before it fails.
    private static func formatDetail(_ f: CMFormatDescription) -> String {
        let t = CMFormatDescriptionGetMediaSubType(f)
        guard let ext = CMFormatDescriptionGetExtensions(f) as? [String: Any],
              let atoms = ext["SampleDescriptionExtensionAtoms"] as? [String: Any] else { return "" }
        let chroma = [0: "4:0:0", 1: "4:2:0", 2: "4:2:2", 3: "4:4:4"]
        if t == kCMVideoCodecType_H264, let d = atoms["avcC"] as? Data, d.count >= 4 {
            let b = [UInt8](d)
            switch Int(b[1]) {   // profile_idc
            case 66, 77, 88, 100: return "4:2:0 8-bit"
            case 110: return "4:2:0 10-bit"
            case 122: return "4:2:2 10-bit"
            case 244, 44: return "4:4:4"
            default: return ""
            }
        }
        if t == kCMVideoCodecType_HEVC, let d = atoms["hvcC"] as? Data, d.count >= 19 {
            let b = [UInt8](d)
            let c = chroma[Int(b[16] & 3)] ?? ""
            return c.isEmpty ? "" : "\(c) \(Int(b[17] & 7) + 8)-bit"
        }
        return ""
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
        return n.failed || missingFiles().contains(n.url.path) || clipUndecodable(id)
    }

    /// The file exists but this Mac cannot decode its video (known once the footage info has been read).
    func clipUndecodable(_ id: String) -> Bool {
        guard let c = show.clip(id) else { return false }
        return clipInfos[c.path]?.undecodable ?? false
    }

    func clipName(_ id: String) -> String { show.clip(id)?.name ?? L("（なし）", "(none)") }

    // MARK: show files

    func openShow() {
        let p = NSOpenPanel()
        p.allowedContentTypes = [ShowStore.fileType, .json]
        p.message = L("ショーのファイル（.syncshow）を開く", "Open a show file (.syncshow)")
        if let d = panelFolder { p.directoryURL = d }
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

    /// An automatic backup opened as a copy: its content is shown, but no file is attached, so nothing saves over it.
    func openBackup(at u: URL) {
        guard let s = ShowStore.read(u) else { notify(L("開けませんでした: \(u.lastPathComponent)", "Couldn't open: \(u.lastPathComponent)")); return }
        saveNow()
        receivedURL = nil
        detachShowFile(forget: true)
        applyShow(chooseSeat(s, asking: true))
        selectedOutput = show.outputs.first?.id
        notify(L("バックアップをコピーとして開きました: \(u.lastPathComponent)（「別名で保存」で残せます）", "Opened a backup as a copy: \(u.lastPathComponent) (use Save As to keep it)"))
    }

    func saveShowAs() {
        let p = NSSavePanel()
        p.allowedContentTypes = [ShowStore.fileType]
        p.nameFieldStringValue = showFile.map { ($0 as NSString).lastPathComponent } ?? "show.syncshow"
        if let d = panelFolder { p.directoryURL = d }
        p.message = L("ショーを保存（映像は同じフォルダに置くと、ほかの Mac でもそのまま開けます）", "Save the show (keep the clips in the same folder so other Macs can open it as is)")
        guard runPanel(p) == .OK, let u = p.url else { return }
        if ShowStore.write(show, to: u) { showFile = u.path; fileShow = show; notify(L("保存: \(u.lastPathComponent)", "Saved: \(u.lastPathComponent)")) }
        else { notify(L("保存できませんでした", "Couldn't save")) }
    }

    /// A copy of the show in ShowStore.base/backups/ before something that cannot be taken back is done.
    private func backUpShow(tag: String) {
        let dir = ShowStore.base.appendingPathComponent("backups", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let f = DateFormatter(); f.dateFormat = "yyyyMMdd-HHmmss"
        _ = ShowStore.write(show, to: dir.appendingPathComponent("\(tag)-\(f.string(from: Date())).syncshow"))
    }

    /// File ▸ Clear This Show: every layer, Slice, position, scale, corner, seat setting and sound goes;
    /// the Footage (movies and folders) stays. ⌘Z brings it back; a copy is kept in backups/ too.
    func clearShow() {
        guard confirm(L("全 Seat・全 Screen をクリアしますか？", "Clear every seat and screen?"),
                      L("全 Seat・全 Screen の Layer・Slice・位置・拡大・四隅・音・Seat の設定をすべて消します（Footage の素材は残ります）。⌘Z で元に戻せます（控えも保存します）。", "Every layer, Slice, position, scale, corner, sound and seat setting of all seats and screens is cleared (the Footage stays). ⌘Z brings it back (a copy is also kept)."),
                      ok: L("すべてクリア", "Clear All"), cancelIsDefault: true) else { return }
        backUpShow(tag: "before-clear")
        var s = Show.make(paths: [])
        s.id = show.id; s.clips = show.clips; s.footageFolders = show.footageFolders
        show = s     // one undo step through the usual change path
        viewSeatID = nil
        selectedLayer = nil; layerPicks = []; selectedCut = nil
        fixSelection()
        notify(L("クリアしました（⌘Z で元に戻す）", "Cleared (⌘Z to undo)"))
    }

    /// File ▸ New Show: an empty show (no footage). The open one is kept as a copy in backups/.
    func newShow() {
        guard confirm(L("新規ショーを作りますか？", "Make a new show?"),
                      L("Footage も Layer もない、空のショーになり、Sync は No-Sync に戻ります（保存した合言葉は残ります）。いまのショーは控えを保存します（保存したファイルは変わりません）。この操作は ⌘Z で戻せません。", "An empty show: no Footage, no layers, and Sync goes back to No-Sync (the saved passphrase stays). The current show is kept as a copy (a saved file is not touched). ⌘Z cannot bring it back."),
                      ok: L("新規ショー", "New Show"), cancelIsDefault: true) else { return }
        saveNow()
        backUpShow(tag: "before-new")
        receivedURL = nil
        detachShowFile(forget: true)
        applyShow(Show.make(paths: []))
        saveNow()
        // A new show starts as No-Sync (Akira 12/8). The saved passphrase is kept, so Sync can be turned on again in Sync Settings.
        let wasSync = syncEnabled || syncWanted
        if wasSync { setSyncEnabled(false) }
        notify(wasSync ? L("新規ショーを作りました（Sync は No-Sync に戻しました）", "Made a new show (Sync is back to No-Sync)") : L("新規ショーを作りました", "Made a new show"))
    }

    func applyShow(_ s: Show) {
        // Another show or seat (opened, the practice show): undo starts again from here.
        undoing = true; show = s; undoing = false
        viewSeatID = nil
        syncTransportClips()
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
        guard master == nil, var t = try? JSONDecoder().decode(Show.self, from: data) else { return }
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
        // With a chosen storage folder, movies this Mac does not have yet are put in its footage/.
        let store = ShowStore.customBase == nil ? nil : ShowStore.base.appendingPathComponent("footage", isDirectory: true)
        if let s = store { add(s) }
        let fm = FileManager.default
        func find(_ p: String) -> String {
            let name = (p as NSString).lastPathComponent
            for d in folders {
                let c = d.appendingPathComponent(name).path
                if fm.fileExists(atPath: c) { return c }
            }
            return (store ?? folders.first ?? ShowStore.base).appendingPathComponent(name).path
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
    var footageStatus: String?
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
        syncTransportClips()
        applyAudio()
        missingCache = (-10, [])
    }

    // MARK: role & audio

    func setRole(master wantMaster: Bool) {
        // Sync off: this Mac is a master with no network (it plays on its own clock), never a follower.
        if !syncEnabled && !wantMaster { setRole(master: true); return }
        if wantMaster {
            if master == nil {
                let initial = follower?.localSchedule() ?? carriedSchedule
                carriedSchedule = nil
                // Outrank every master heard so far, whatever this Mac's wall clock says.
                let since = max(Date().timeIntervalSince1970, (follower?.highestSince ?? 0) + 0.001)
                follower?.stop(); follower = nil
                footage.stop(); pendingSwaps = [:]
                do {
                    let m = try Master(transport: transport, broadcast: opts.broadcast, extraTargets: opts.extra,
                                       initial: initial, since: since,
                                       fileLabel: { [weak self] in self?.show.fileLabel ?? "" },
                                       loopPolicy: { [weak self] in (self?.show.loopTogether ?? true, self?.show.loopLength ?? 0) },
                                       networked: syncEnabled)
                    m.ident = { [weak self] in self?.showIdent ?? false }
                    m.assign = { [weak self] in self?.seatAssign ?? [:] }
                    m.screenAssign = { [weak self] in self?.screenAssign ?? [:] }
                    m.editing = { [weak self] in self?.editingBeacon }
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
                    if syncEnabled { notify(L("マスターになりました", "This Mac is now the master")) }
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
                    f.seatRequest = { [weak self] in self?.activeSeatRequest }
                    f.moveRequest = { [weak self] in self?.activeMoveRequest }
                    f.onPresence = { [weak self] m in DispatchQueue.main.async { self?.hearPresence(m) } }
                    f.onShow = { [weak self] data, ref in self?.receiveShow(data, ref: ref) }
                    f.onMasterHost = { [weak self] host, port in self?.footageHost(host, port) }
                    f.onSeatAssign = { [weak self] a in DispatchQueue.main.async { self?.applySeatAssign(a) } }
                    f.onCueActions = { [weak self] a in self?.runCueActions(a) }
                    f.onEditing = { [weak self] e in DispatchQueue.main.async { self?.applyEditing(e) } }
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

    /// Cue commands whose time has come (docs/design/cue-runtime.md). The `cue:<Cue ID>` layers are drawn by the
    /// renderer in the next step; for now the actions are only noted in the log.
    private func runCueActions(_ actions: [CueAction]) {
        let now = hostNow()
        for a in actions {
            var isStart = false, wantAudio = false
            if case .start(_, _, _, _, _, _, let au) = a { isStart = true; wantAudio = au }
            if case .start(_, _, _, _, let speed, _, _) = a, speed != 1 { NSLog("SyncPlayer cue: speed \(speed) is not supported yet, playing at 1") }
            for e in cueLayers.apply(a, now: now) {
                switch e {
                case .open(let id, let clip, let fromS):
                    guard let c = show.clips.first(where: { $0.id == clip || $0.name == clip }) else {
                        NSLog("SyncPlayer cue: no footage named \(clip) for cue \(id)")
                        cueLayers.remove(id); follower?.cueEnded(id)
                        continue
                    }
                    transport.startCue(id, path: c.path, fromS: fromS, audio: wantAudio)
                case .close(let id):
                    transport.stopCue(id)
                    if !isStart { follower?.cueEnded(id) }   // a restart closes the old layer but the cue goes on
                case .hold(let id, let atS): transport.holdCue(id, atS: atS)
                case .play(let id, let fromS): transport.playCue(id, fromS: fromS)
                }
            }
        }
    }

    /// The cue layers to draw on top of a Screen's own layers (newest in front). They use the look of the Screen's
    /// first layer (position, corners), so the picture lands where the Screen's picture does.
    private func cueLayerList(look: DisplaySettings?) -> [Layer] {
        let now = hostNow()
        return cueLayers.order.compactMap { id in
            guard let item = cueLayers.items[id] else { return nil }
            var l = Layer(clipID: "cue:" + id, look: look ?? DisplaySettings())
            l.id = "cue:" + id
            l.opacity = cueLayers.opacity(of: id, now: now, live: follower?.liveOpacity(cue: id, base: item.base))
            transport.setCueVolume(id, l.opacity)
            return l
        }
    }

    /// Every tick: end the cue layers whose movie is over.
    private func tickCues() {
        guard !cueLayers.order.isEmpty else { return }
        for id in cueLayers.finished(now: hostNow(), durationOf: { [weak self] in self?.transport.cueDuration($0) }) {
            cueLayers.remove(id)
            transport.stopCue(id)
            follower?.cueEnded(id)
        }
    }

    private func refreshTitles() {
        for (i, o) in show.outputs.enumerated() { outputs[o.id]?.apply(o, index: i, title: outputTitle(o)) }
        // The version and build (commit) in the title, so each Mac shows which one it runs (Akira 2026-11-26).
        control?.title = L("SyncPlayer \(AppModel.version) — 操作 — ", "SyncPlayer \(AppModel.version) — Control — ") + roleWord + " — \(opts.name)"
    }

    func toggleRole() {
        if !syncEnabled { notify(L("No-Sync なので、マスター・フォロワーは切り替えられません（Sync メニュー → Sync 設定…）", "Role can't change in No-Sync (Sync menu → Sync Settings…)")); return }
        setRoleByHand(master: master == nil)
    }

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
    var exhibitTakenOver = false

    // MARK: sync on/off (docs/design/sync-onoff-passphrase.md)

    /// Off (the start value): this Mac opens no port, advertises and browses nothing, sends nothing and plays
    /// on its own clock. The setting is kept per Mac; --sync on|off overrides it for one launch (--master / --follower alone do not turn Sync on).
    @Published private(set) var syncEnabled = false
    /// What the user chose (Sync), even when it cannot run yet because there is no passphrase.
    @Published private(set) var syncWanted = false
    /// Why Sync was asked for but is off (passphrase missing or unreadable). Shown on the control bar and in Sync Settings.
    @Published var passphraseProblem: String?
    @Published private(set) var hasPassphrase = false
    private var carriedSchedule: Schedule?
    /// Save a passphrase for this Mac and use it at once: the sockets and tunnels read `Sp2Session.current` for every
    /// datagram and connection, so a new room needs no restart. If Sync was chosen but waited for a passphrase, it starts now.
    func savePassphrase(_ p: String) -> Bool {
        guard SyncPassphrase.isValid(p), SyncPassphrase.save(p) else { return false }
        hasPassphrase = true
        passphraseProblem = nil
        Sp2Session.current = Sp2Session(passphrase: Sp2.normalize(p))
        if syncWanted && !syncEnabled { setSyncEnabled(true) }
        return true
    }
    private var roleWord: String {
        if !syncEnabled { return "No-Sync" }
        return isMaster ? L("マスター", "Master") : L("フォロワー", "Follower")
    }

    /// Turn sync on or off by hand: remembered for this Mac. Playback carries on from where it is.
    func setSyncEnabled(_ on: Bool) {
        syncWanted = on
        UserDefaults.standard.set(on, forKey: "syncEnabled")
        if on, Sp2Session.current == nil {
            guard let pass = SyncPassphrase.load() else {
                notify(L("合言葉が要ります（Sync 設定で、新しい部屋を作るか、合言葉を入れる）", "A passphrase is needed (create a room or enter it in Sync Settings)")); return
            }
            Sp2Session.current = Sp2Session(passphrase: pass)
        }
        guard on != syncEnabled else { return }
        carriedSchedule = master?.schedule ?? follower?.localSchedule()
        master?.stop(); master = nil
        follower?.stop(); follower = nil
        footage.stop(); pendingSwaps = [:]
        masterDevices = nil
        syncEnabled = on
        if on {
            startPresence()
        } else {
            presenceTimer?.invalidate(); presenceTimer = nil
            presenceBrowser.stop()
        }
        setRole(master: on ? exhibitMaster : true)
        notify(on ? L("Sync にしました", "Switched to Sync") : L("No-Sync にしました（この Mac だけで再生します）", "Switched to No-Sync (this Mac plays alone)"))
    }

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

    /// Reopen the app within ~20 s when it ends by itself (crash, force quit). This Mac only.
    @Published private(set) var relaunchOn = Relaunch.wanted
    var reopenAfterCrash: Bool {
        get { relaunchOn }
        set {
            UserDefaults.standard.set(newValue, forKey: Relaunch.defaultsKey)
            if !Relaunch.apply(newValue) { notify(L("落ちたら開き直す設定ができません", "Can't set Reopen After a Crash")) }
            relaunchOn = Relaunch.wanted
        }
    }

    func applyAudio() {
        transport.setSounds(Show.sounds(of: show.seat), on: audioOn)
    }

    // The sound controls act on the shown seat (own seat: this Mac plays it; another seat: it is written
    // to that seat's entry and reaches that seat's PC with the show, Akira 2026-12-05).
    private var viewSeatIndex: Int? {
        isViewingOtherSeat ? show.seats.firstIndex { $0.id == viewSeatID } : nil
    }
    /// The shown seat's sound switch (another seat: its saved value, off when never set).
    var viewAudioOn: Bool { viewSeatIndex.map { show.seats[$0].audioOn ?? false } ?? audioOn }
    /// The sounds of the shown seat (its own, or another seat's).
    var viewSounds: [SeatSound] { Show.sounds(of: viewSeatIndex.map { show.seats[$0] } ?? show.seat) }
    /// Which Screens of the shown seat use a movie, as a short label ("Screen 1・2"): the Audio tab lists every
    /// movie of the seat, while the Layers list shows one Screen only (Akira 2026-12-07).
    func screensUsing(_ clipID: String) -> String {
        let names = viewSeatOutputs.filter { $0.layers.contains { $0.clipID == clipID } }.map(\.name)
        return AppModel.joinScreenNames(names)
    }
    static func joinScreenNames(_ names: [String]) -> String {
        let prefix = "Screen "
        if !names.isEmpty && names.allSatisfy({ $0.hasPrefix(prefix) }) {
            return prefix + names.map { String($0.dropFirst(prefix.count)) }.joined(separator: "・")
        }
        return names.joined(separator: "・")
    }
    var viewAudioClip: String { viewSounds.first?.clip ?? "" }
    /// The clips the sound menu offers: those on the shown seat's layers.
    var viewAudioChoices: [Clip] {
        let ids = Show.layerClipIDs(of: viewSeatIndex.map { show.seats[$0] } ?? show.seat)
        return ids.compactMap { id in show.clips.first { $0.id == id } }
    }
    var viewAudioVolume: Double { viewSounds.first?.level ?? 1 }
    var viewAudioDevice: String? { viewSounds.first?.device }

    /// Change the shown seat's list of sounds. The first row is also written to the single-sound fields (older versions).
    func editSounds(_ f: (inout [SeatSound]) -> Void) {
        guard let i = viewSeatIndex ?? show.seats.firstIndex(where: { $0.id == show.seatID }) else { return }
        var list = Show.sounds(of: show.seats[i])
        f(&list)
        list = SeatSound.cleaned(list)
        var s = show
        s.seats[i].sounds = list
        s.seats[i].audioClip = list.first?.clip
        s.seats[i].audioVolume = list.first?.volume
        s.seats[i].audioDevice = list.first?.device
        show = s
        if viewSeatIndex == nil { applyAudio() }
    }

    /// A Layer's sound switch (Akira 2026-12-07): sound only comes from Layers, so a Layer's switch is the
    /// shown seat's sound row for the Layer's movie, and the Sounds panel is the same rows. ON = the row exists and
    /// is not muted. Layers that show the same movie share the one switch.
    func layerSoundOn(_ l: Layer) -> Bool { viewSounds.contains { $0.clip == l.clipID && $0.muted != true } }

    func toggleLayerSound(_ layerID: String) {
        guard let l = viewSeatLayer(layerID) else { return }
        setLayerSound(l, on: !layerSoundOn(l))
    }

    func setLayerSound(_ l: Layer, on: Bool) {
        if viewSounds.contains(where: { $0.clip == l.clipID }) {
            updateSound(l.clipID) { $0.muted = on ? nil : true }
        } else if on {
            editSounds { $0.append(SeatSound(clip: l.clipID)) }
        }
        // A Layer's sound is heard only while the seat's sound is on: switching a Layer on switches it on.
        if on && !viewAudioOn { setAudio(true) }
    }

    private func viewSeatLayer(_ id: String) -> Layer? {
        let seat = viewSeatIndex.map { show.seats[$0] } ?? show.seat
        return seat.outputs.flatMap(\.layers).first { $0.id == id }
    }

    /// Add a sound row: the first movie on the seat's layers that has none yet. Nil when every movie has one.
    @discardableResult func addSound() -> Bool {
        let have = Set(viewSounds.map(\.clip))
        guard let c = viewAudioChoices.first(where: { !have.contains($0.id) }) else { return false }
        editSounds { $0.append(SeatSound(clip: c.id)) }
        return true
    }
    func removeSound(_ clip: String) { editSounds { $0.removeAll { $0.clip == clip } } }
    func updateSound(_ clip: String, _ f: (inout SeatSound) -> Void) {
        editSounds { l in if let k = l.firstIndex(where: { $0.clip == clip }) { f(&l[k]) } }
    }
    /// Change which movie a row plays (not one that another row already has).
    func setSoundClip(_ clip: String, to new: String) {
        guard new != clip, !viewSounds.contains(where: { $0.clip == new }) else { return }
        updateSound(clip) { $0.clip = new }
    }

    // The single-sound controls act on the first row (kept for the keys and the seat-follow tests).
    func setAudioVolume(_ v: Double) {
        let v = min(1, max(0, v))
        if viewSounds.isEmpty { addSound() }
        if let c = viewSounds.first?.clip { updateSound(c) { $0.volume = v } }
    }

    /// uid nil = the system's default output.
    func setAudioDevice(_ uid: String?) {
        if viewSounds.isEmpty { addSound() }
        if let c = viewSounds.first?.clip { updateSound(c) { $0.device = uid } }
    }

    func setAudio(_ on: Bool) {
        if let i = viewSeatIndex {
            show.seats[i].audioOn = on
            notify(on ? L("Seat \(viewSeatName) の音を出します", "Sound on for Seat \(viewSeatName)") : L("Seat \(viewSeatName) は消音", "Seat \(viewSeatName) muted"))
            return
        }
        audioOn = on
        applyAudio()
        if show.audioOn != on { show.audioOn = on }   // kept in this Mac's show
        notify(on ? L("音を出します", "Sound on") : L("消音", "Muted"))
    }

    func setAudioClip(_ id: String?) {
        guard let id else { return }
        if let first = viewSounds.first?.clip { setSoundClip(first, to: id) }
        else { editSounds { $0.append(SeatSound(clip: id)) } }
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
    var longUntil = 0.0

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
        // The Cut paths of the selected layer on the preview itself.
        pv.cutOverlay.isOn = { [weak self] in self?.cutPathMode ?? false }
        pv.cutOverlay.context = { [weak self] in
            guard let self, let i = self.selectedLayerIndex, self.editOutputs[i.o].id == self.selectedOutput else { return nil }
            let l = self.editOutputs[i.o].layers[i.l]
            guard let c = self.show.cut(of: l), !c.shape.isEmpty || !c.more.isEmpty, let clip = self.show.clips.first(where: { $0.id == l.clipID }) else { return nil }
            return CutPathOverlay.Context(clipID: clip.id, cut: c, look: l.look, viewAspect: self.selectedOutputAspect, videoAspect: self.layerAspect(l))
        }
        pv.cutOverlay.edit = { [weak self] clip, cut, change in self?.updateCut(clipID: clip, cutID: cut, change) }
        pv.cutOverlay.setDelete = { [weak self] f in self?.cutPointDelete = f }
        pv.cutOverlay.stamp = { [weak self] in self?.cutEditorClickAt = Date() }
        // Click the preview to select the layer under the pointer (frontmost first, like Adobe).
        pv.overlay.pick = { [weak self] p in self?.pickLayer(at: p) }
        pv.overlay.duplicateForDrag = { [weak self] in self?.duplicateLayer() }   // ⌥-drag copies (Illustrator)
        // Several layers: drag a rectangle from empty space, ⇧ / ⌘ click, right-click the picked group (Akira 2026-12-07).
        pv.overlay.toggleAt = { [weak self] p in self?.toggleLayerPick(at: p) }
        pv.overlay.marquee = { [weak self] r, add in self?.marqueeSelect(r, additive: add) }
        pv.overlay.marqueeEnd = { [weak self] in self?.marqueeBase = nil; self?.marqueeHits = nil }
        pv.overlay.multiMenu = { [weak self] p in self?.makeMultiLayerMenu(at: p) }
        pv.overlay.pickedBoxes = { [weak self] in self?.pickedLayerBoxes() ?? [] }
        pv.overlay.groupBegin = { [weak self] in self?.groupBegin() }
        pv.overlay.groupMoveBy = { [weak self] dx, dy in self?.groupMove(dx, dy) }
        pv.overlay.groupScaleBy = { [weak self] f, o in self?.groupScale(f, about: o) }
        pv.overlay.groupTurnBy = { [weak self] d, c in self?.groupTurn(d, about: c) }
        pv.overlay.groupEnd = { [weak self] in self?.groupEnd() }
        // A press on the preview: Delete (or fn+Delete) then removes the selected layer, asking first by default
        // (the same question as in the Layers list, with its "Don't ask again" and the Settings switch) (Akira 2026-12-07).
        pv.overlay.pressed = { [weak self] in
            guard let self else { return }
            self.arrowTarget = nil
            self.previewKeys = self.editMode == .none
            self.deleteTarget = self.editMode == .none && (self.selectedLayer != nil || !self.layerPicks.isEmpty) ? { [weak self] in self?.removeLayer() } : nil
        }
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
        box.outputPixels = { [weak self] in self?.selectedOutputPixels ?? CGSize(width: 1920, height: 1080) }
        box.onZoom = { [weak self] z in self?.previewZoom = z }
        box.onClipDrop = { [weak self] ids, at in self?.dropClipsOnPreview(ids, at: at) ?? false }

        let screen = NSScreen.main ?? NSScreen.screens[0]
        let vf = screen.visibleFrame
        let w = min(1180, vf.width - 40), h = min(760, vf.height - 40)
        let win = NSWindow(contentRect: NSRect(x: vf.minX + 20, y: vf.minY + 20, width: w, height: h),
                           styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        win.isReleasedWhenClosed = false
        win.minSize = NSSize(width: 960, height: 600)
        win.contentView = NSHostingView(rootView: ControlView(model: self, status: status).toggleStyle(CheckLabelToggleStyle()))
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

    // MARK: several layers in the Preview

    var marqueeBase: Set<String>?
    var marqueeHits: [String]?

    /// The ids of the picked layers (the focus layer when only one).
    private var pickedIDs: Set<String> { layerPicks.isEmpty ? Set([selectedLayer].compactMap { $0 }) : layerPicks }

    /// Make `ids` the picked layers (one = a plain selection). The list's rule: the focus is set under `rowClicking`.
    private func applyPicks(_ ids: [String]) {
        guard let first = ids.first else { deselectLayers(); return }
        layerDeselected = false
        rowClicking = true; defer { rowClicking = false }
        if selectedLayer != first { selectedLayer = first }
        layerPicks = ids.count > 1 ? Set(ids) : []
        deleteTarget = { [weak self] in self?.removeLayer() }
        redrawOverlays()
    }

    /// ⇧ / ⌘ click in the Preview: add the layer under the pointer to the picked layers, or take it out.
    func toggleLayerPick(at p: SIMD2<Double>) {
        guard let l = topLayer(at: p) else { return }
        var ids = pickedIDs
        if ids.contains(l.id) { ids.remove(l.id) } else { ids.insert(l.id) }
        let order = (selectedOutputConfig?.layers ?? []).reversed().map(\.id)   // front first
        applyPicks(order.filter { ids.contains($0) })
    }

    /// A rectangle dragged in the Preview (normalized, y up): the visible layers whose box it touches are picked.
    func marqueeSelect(_ r: CGRect, additive: Bool) {
        guard let o = selectedOutputConfig else { return }
        if additive && marqueeBase == nil { marqueeBase = pickedIDs }
        let base = additive ? (marqueeBase ?? []) : []
        let va = selectedOutputAspect
        var hit = Set(base)
        for l in o.layers where l.visible && !l.isLocked {
            if let b = layerBox(l, viewAspect: va), b.intersects(r) { hit.insert(l.id) }
        }
        let ids = o.layers.reversed().map(\.id).filter { hit.contains($0) }
        if marqueeHits == ids { return }   // not on every mouse move
        marqueeHits = ids
        applyPicks(ids)
    }

    /// The selected output's display in pixels (the same when windowed or full screen).
    var selectedOutputPixels: CGSize {
        guard let o = selectedOutputConfig else { return CGSize(width: 1920, height: 1080) }
        let sc = NSScreen.screens.indices.contains(o.screen) ? NSScreen.screens[o.screen] : (NSScreen.main ?? NSScreen.screens[0])
        return CGSize(width: sc.frame.width * sc.backingScaleFactor, height: sc.frame.height * sc.backingScaleFactor)
    }

    /// The layers the arrow keys act on: the picked ones, else the selected one.
    var nudgeTargets: Set<String> { layerPicks.isEmpty ? Set([selectedLayer].compactMap { $0 }) : layerPicks }

    /// True after a click in the Preview (until the next click anywhere else): the arrow keys move the picked layers.
    var previewKeys = false

    /// The settings of a layer moved by whole Screen pixels (dx right, dy up) on a Screen of `size` pixels.
    static func nudged(_ s: DisplaySettings, dxPx: Double, dyPx: Double, size: CGSize) -> DisplaySettings {
        guard size.width > 0, size.height > 0 else { return s }
        return groupMoved(s, dx: dxPx / Double(size.width), dy: dyPx / Double(size.height))
    }

    /// Arrow keys after a click in the Preview: the picked layers (or the selected one) move by whole Screen pixels.
    /// Keys in quick succession are one undo step (recordUndo: 0.7 s).
    func nudgeLayers(dxPx: Double, dyPx: Double) {
        let ids = nudgeTargets
        guard !ids.isEmpty, let oi = editOutputIndex else { return }
        let size = selectedOutputPixels
        var outs = editOutputs
        for k in outs[oi].layers.indices where ids.contains(outs[oi].layers[k].id) {
            outs[oi].layers[k].look = AppModel.nudged(outs[oi].layers[k].look, dxPx: dxPx, dyPx: dyPx, size: size)
        }
        editOutputs = outs
        redrawOverlays()
    }

    // MARK: group transform of several picked layers (Akira 2026-12-07)

    /// The picked layers' settings when the drag began; every step is computed from these, so the result does not drift.
    private var groupStart: [String: DisplaySettings]?

    func groupBegin() {
        guard layerPicks.count > 1, let o = selectedOutputConfig else { return }
        AppModel.undoHold = true; AppModel.undoHoldUsed = false   // the whole drag is one undo step
        groupStart = Dictionary(uniqueKeysWithValues: o.layers.filter { layerPicks.contains($0.id) && !$0.isLocked }.map { ($0.id, $0.look) })
        groupKeep = (selectedLayer, layerPicks)
    }
    /// The selection the drag began with: the picked layers stay picked after the drag (Akira 2026-12-08: it was lost).
    private var groupKeep: (focus: String?, picks: Set<String>)?
    func groupEnd() {
        groupStart = nil; AppModel.undoHold = false
        guard let keep = groupKeep else { return }
        groupKeep = nil
        let restore = { [weak self] in
            guard let self, keep.picks.count > 1, self.layerPicks != keep.picks else { return }
            self.rowClicking = true; defer { self.rowClicking = false }
            if self.selectedLayer != keep.focus { self.selectedLayer = keep.focus }
            self.layerPicks = keep.picks
            self.redrawOverlays()
        }
        restore()
        DispatchQueue.main.async(execute: restore)   // a change that lands just after the mouse-up
    }

    /// Where a layer's middle is on the Screen (normalized): its own middle plus its position.
    static func layerMiddle(_ s: DisplaySettings, viewAspect: Double, videoAspect: Double) -> SIMD2<Double> {
        let P = Warp.place(s, viewAspect: viewAspect, videoAspect: videoAspect)
        return P.c + P.pos
    }
    /// The settings that move a layer by (dx, dy) of the Screen.
    static func groupMoved(_ s: DisplaySettings, dx: Double, dy: Double) -> DisplaySettings {
        var t = s; t.posX += dx; t.posY += dy; return t
    }
    /// The settings that scale the layer by `f` about the point `o` (its middle goes to o + f (middle - o)).
    static func groupScaled(_ s: DisplaySettings, f: Double, about o: SIMD2<Double>, viewAspect: Double, videoAspect: Double) -> DisplaySettings {
        let m = layerMiddle(s, viewAspect: viewAspect, videoAspect: videoAspect)
        let m2 = o + (m - o) * f
        var t = s
        t.posX += m2.x - m.x; t.posY += m2.y - m.y
        t.scale = max(0.01, s.scale * f)
        return t
    }
    /// The settings that turn the layer by `deg` (counter-clockwise) about the point `c`; the turn is made in pixels,
    /// so x is multiplied by the Screen's aspect first.
    static func groupTurned(_ s: DisplaySettings, deg: Double, about c: SIMD2<Double>, viewAspect: Double, videoAspect: Double) -> DisplaySettings {
        let m = layerMiddle(s, viewAspect: viewAspect, videoAspect: videoAspect)
        let a = viewAspect > 0 ? viewAspect : 16.0 / 9.0
        let th = deg * .pi / 180
        let vx = (m.x - c.x) * a, vy = m.y - c.y
        let m2 = SIMD2(c.x + (vx * cos(th) - vy * sin(th)) / a, c.y + vx * sin(th) + vy * cos(th))
        var t = s
        t.posX += m2.x - m.x; t.posY += m2.y - m.y
        t.rotation = s.rotation + deg
        return t
    }

    private func groupApply(_ f: (DisplaySettings, Double, Double) -> DisplaySettings) {
        guard let start = groupStart, let oi = selectedOutputConfig.flatMap({ o in editOutputs.firstIndex { $0.id == o.id } }) else { return }
        let va = selectedOutputAspect
        var outs = editOutputs
        for k in outs[oi].layers.indices {
            let l = outs[oi].layers[k]
            guard let s0 = start[l.id] else { continue }
            outs[oi].layers[k].look = f(s0, va, layerAspect(l))
        }
        editOutputs = outs
        redrawOverlays()
    }
    func groupMove(_ dx: Double, _ dy: Double) { groupApply { s, _, _ in AppModel.groupMoved(s, dx: dx, dy: dy) } }
    func groupScale(_ f: Double, about o: SIMD2<Double>) {
        groupApply { s, va, v in AppModel.groupScaled(s, f: f, about: o, viewAspect: va, videoAspect: v) }
    }
    func groupTurn(_ deg: Double, about c: SIMD2<Double>) {
        groupApply { s, va, v in AppModel.groupTurned(s, deg: deg, about: c, viewAspect: va, videoAspect: v) }
    }

    /// The boxes of the picked layers (only while several are picked: one layer has its frame).
    func pickedLayerBoxes() -> [CGRect] {
        guard layerPicks.count > 1, let o = selectedOutputConfig else { return [] }
        let va = selectedOutputAspect
        return o.layers.filter { layerPicks.contains($0.id) }.compactMap { layerBox($0, viewAspect: va) }
    }

    /// Right-click on one of several picked layers: what can be done with the group.
    func makeMultiLayerMenu(at p: SIMD2<Double>) -> NSMenu? {
        guard layerPicks.count > 1, let l = topLayer(at: p), layerPicks.contains(l.id) else { return nil }
        let menu = NSMenu()
        addDistributeItems(to: menu)
        menu.addItem(.separator())
        menu.addItem(MenuAction.item(L("複製", "Duplicate"), key: "") { [weak self] in self?.duplicateLayer() })
        menu.addItem(MenuAction.item(L("レイヤー \(layerPicks.count) つを消す…", "Delete \(layerPicks.count) Layers…"), key: "") { [weak self] in self?.removeLayer() })
        return menu
    }

    /// 「Screen に対して均等配置」: horizontally, vertically or in a grid, each layer fitted in its cell
    /// with its own aspect kept (Akira 2026-12-07; the stretching variant was dropped).
    func addDistributeItems(to menu: NSMenu) {
        let n = layerPicks.count
        guard n > 1 else { return }
        let sub = NSMenu()
        sub.addItem(MenuAction.item(L("水平に均等", "Horizontally"), key: "") { [weak self] in self?.distributeOnScreen(.horizontal) })
        sub.addItem(MenuAction.item(L("垂直に均等", "Vertically"), key: "") { [weak self] in self?.distributeOnScreen(.vertical) })
        let auto = Int(ceil(sqrt(Double(n))))
        let grid = NSMenu()
        for c in Array(Set([auto] + Array(2...max(2, min(n - 1, 5))))).sorted() where c <= n {
            let rows = Int(ceil(Double(n) / Double(c)))
            let t = c == auto ? L("\(c) × \(rows)（自動）", "\(c) × \(rows) (auto)") : "\(c) × \(rows)"
            grid.addItem(MenuAction.item(t, key: "") { [weak self] in self?.distributeOnScreen(.grid(cols: c)) })
        }
        let gi = NSMenuItem(title: L("格子に均等（列 × 行）", "Grid (columns × rows)"), action: nil, keyEquivalent: ""); gi.submenu = grid
        sub.addItem(gi)
        let item = NSMenuItem(title: L("Screen に対して均等配置（縦横比を保つ）", "Distribute Evenly on Screen (keep aspect)"), action: nil, keyEquivalent: "")
        item.submenu = sub
        menu.addItem(item)
    }

    enum DistributeKind { case horizontal, vertical, grid(cols: Int) }

    /// Fit each picked layer, in order, into its cell of the Screen: the largest size at its own aspect, centred in the
    /// cell. The corners and the mesh are reset (the layer is a plain picture again); one undo step.
    func distributeOnScreen(_ kind: DistributeKind) {
        guard let oi = editOutputIndex else { return }
        let ids = layerPicks
        guard ids.count > 1 else { return }
        let va = selectedOutputAspect
        let layers = editOutputs[oi].layers
        let items: [(idx: Int, c: CGPoint)] = layers.indices.compactMap { i in
            guard ids.contains(layers[i].id), let b = layerBox(layers[i], viewAspect: va) else { return nil }
            return (i, CGPoint(x: b.midX, y: b.midY))
        }
        let n = items.count
        guard n > 1 else { return }
        let cols: Int, rows: Int
        var ordered: [(idx: Int, c: CGPoint)]
        switch kind {
        case .horizontal: cols = n; rows = 1; ordered = items.sorted { $0.c.x < $1.c.x }
        case .vertical: cols = 1; rows = n; ordered = items.sorted { $0.c.y > $1.c.y }
        case .grid(let c):
            cols = max(1, min(c, n)); rows = Int(ceil(Double(n) / Double(cols)))
            let byY = items.sorted { $0.c.y > $1.c.y }   // top row first
            ordered = []
            for r in 0..<rows {
                let row = byY[(r * cols)..<min(n, (r + 1) * cols)].sorted { $0.c.x < $1.c.x }
                ordered += row
            }
        }
        var rects: [(Int, [Double])] = []
        for (k, it) in ordered.enumerated() {
            let r = k / cols, c = k % cols
            let inRow = r == rows - 1 ? n - (rows - 1) * cols : cols      // the last row may be short: centred
            let cw = 1.0 / Double(cols), ch = 1.0 / Double(rows)
            let x0 = (Double(cols - inRow) / 2 + Double(c)) * cw
            let y1 = 1 - Double(r) * ch
            rects.append((it.idx, Self.fitRect(cell: (x0, y1 - ch, cw, ch), videoAspect: layerAspect(layers[it.idx]), viewAspect: va)))
        }
        for (i, corners) in rects {
            var s = editOutputs[oi].layers[i].look
            s.resetTransform(); s.resetMesh(); s.corners = corners
            editOutputs[oi].layers[i].look = s
        }
        notify(L("\(n) つのレイヤーを均等に並べました（⌘Z で戻せる）", "Distributed \(n) layers evenly (⌘Z undoes)"))
    }

    /// The corners [x0,yB, x1,yB, x1,yT, x0,yT] (normalized, y up) of the largest rectangle of the video's aspect
    /// that fits in a cell (x, yBottom, w, h) of a Screen of the given aspect, centred.
    static func fitRect(cell: (Double, Double, Double, Double), videoAspect: Double, viewAspect: Double) -> [Double] {
        let (cx, cy, cw, ch) = cell
        let ratio = max(0.01, videoAspect) / max(0.01, viewAspect)   // width / height in normalized units
        var w = cw, h = cw / ratio
        if h > ch { h = ch; w = ch * ratio }
        let x0 = cx + (cw - w) / 2, y0 = cy + (ch - h) / 2
        return [x0, y0, x0 + w, y0, x0 + w, y0 + h, x0, y0 + h]
    }

    /// The frontmost visible layer of the selected output that shows a picture at window point p
    /// (the layers are tried from the top of the stack down, along each one's own bent shape).
    func topLayer(at p: SIMD2<Double>) -> Layer? {
        guard let o = selectedOutputConfig else { return nil }
        let view = selectedOutputAspect
        for l in o.layers.reversed() where l.visible && l.opacity > 0.01 && !l.isLocked {   // a locked layer is not picked in the Preview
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
        guard let id = selectedOutput else { return 16.0 / 9.0 }
        if let w = outputs[id] { return w.viewAspect }
        // Another seat's screen has no window here: the shape of the display it is set to.
        if let o = selectedOutputConfig, NSScreen.screens.indices.contains(o.screen) {
            let f = NSScreen.screens[o.screen].frame
            if f.height > 0 { return Double(f.width / f.height) }
        }
        return 16.0 / 9.0
    }

    func toggleControl() {
        guard let c = control else { return }
        // By frames: a hidden window may not report its screen.
        let coveredScreen = outputs.values.contains { $0.covers && $0.window.frame.intersects(c.frame) }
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
            let up = w.covers && !panelOpen && (!leftFront || w.window.screen != main)
            let level: NSWindow.Level = up ? OutputWindow.fullLevel : .normal
            if w.window.level != level { w.window.level = level }
        }
        if let c = control {
            let raise = controlRaised && !leftFront && !panelOpen && outputs.values.contains { $0.covers }
            let level: NSWindow.Level = raise ? NSWindow.Level(rawValue: OutputWindow.fullLevel.rawValue + 1) : .normal
            if c.level != level { c.level = level }
        }
        // Settings, the key list and Collect Files: opened while an output is full screen, they come
        // above it (check 40 L2). Left open when an output becomes full screen, they are closed, so
        // the full screen shows only the picture (regression 28, check 41 M1).
        let anyFull = outputs.values.contains { $0.covers }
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
    func raisePanel(_ w: NSWindow?) {
        guard let w else { return }
        if outputs.values.contains(where: { $0.covers }) { raisedPanels.insert(ObjectIdentifier(w)) }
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
                 suppressTitle: String? = nil, icon: NSImage? = nil, cancelIsDefault: Bool = false) -> Bool {
        if let k = skip, !asks(k) { return true }
        let skippable = skip != nil
        let a = NSAlert()
        a.icon = icon ?? AlertPicture.symbol(skip == .quit ? "power" : skip == nil ? "questionmark.circle" : "trash")
        a.messageText = title
        a.informativeText = detail
        a.addButton(withTitle: ok)
        a.addButton(withTitle: L("やめる", "Cancel"))
        if cancelIsDefault {   // Return picks Cancel; the action needs a click
            a.buttons[0].keyEquivalent = ""
            a.buttons[1].keyEquivalent = "\r"
        }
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
        case layer, clip, output, seat, quit, ident
        var id: String { rawValue }
        var label: String {
            switch self {
            case .layer: return L("レイヤーを消すとき", "Deleting layers")
            case .clip: return L("素材から外すとき", "Removing footage")
            case .output: return L("Screen を消すとき", "Deleting screens")
            case .seat: return L("Seat を消すとき", "Deleting seats")
            case .quit: return L("SyncPlayer を終了するとき（⌘Q・Q）", "Quitting SyncPlayer (⌘Q, Q)")
            case .ident: return L("全台に名前と番号を出すとき（N）", "Showing names and numbers on every Mac (N)")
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

    /// N: on the master with followers listening it overlays every Mac, so turning it on asks first (turning it off never asks).
    func toggleIdent() {
        if !showIdent, isMaster, !peers.isEmpty {
            guard confirm(L("全台の映像に名前と番号が重なります。入れますか？", "Names and numbers will appear on every Mac's picture. Turn on?"),
                          L("展示中に押すと、お客さんにも見えます。消すときは N をもう一度。", "During a show visitors will see them. Press N again to turn them off."),
                          ok: L("入れる", "Turn on"), skip: .ident, suppressTitle: L("次から確かめない", "Don't ask again")) else { return }
        }
        showIdent.toggle()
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
        guard let o = editOutputs.firstIndex(where: { $0.id == o0 }),
              let l = editOutputs[o].layers.firstIndex(where: { $0.id == l0 }) else { return }
        editOutputs[o].layers[l].mask = u.path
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
               : editMode == .bezier ? L("Bezier: 点を押すとハンドルが出る。四角いハンドルをドラッグで曲げる", "Bezier: pick a point to show its handles; drag a square handle to bend the curve")
               : L("変形の編集を終了", "Finished editing the warp"))
    }

    // MARK: keys (methods in AppModel+Keys.swift; the state they use stays here)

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
    var clickMonitor: Any?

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
    var playingSince: Double?
    var droppedAtPlay = 0
    private var lowestDraw: Double?
    var droppedMinute: (at: Double, base: Int, last: Int) = (0, 0, 0)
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
        tickCues()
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
        if master != nil && !ps.isEmpty { learned("synced"); autoSeatPeers(ps); followScreenPicks(ps); followLayerPicks(ps); followMoveRequests(ps); followSeatRequests(ps) }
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
        if isMaster && !syncEnabled {
            return playing ? (L("再生中 ・ No-Sync（この Mac だけで再生）", "Playing ・ No-Sync (this Mac only)"), 1)
                           : (L("停止中 ・ No-Sync（この Mac だけ。space で再生）", "Stopped ・ No-Sync (this Mac only; space to play)"), 0)
        }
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
        guard syncEnabled else { if netBlocked { netBlocked = false }; return }
        if probe == nil { probe = try? UDPSocket(port: 0, broadcast: true) }
        guard let p = probe else { return }
        p.send(Message(k: "x").encoded(), to: UDPSocket.address(opts.broadcast, Ports.beacon))
        let blocked = [EHOSTUNREACH, ENETUNREACH, EPERM, EACCES].contains(p.lastError)
        if blocked != netBlocked { netBlocked = blocked }
    }

    // MARK: the check before an exhibition (methods in AppModel+Exhibit.swift)

    @Published var checks: [CheckItem] = []
    @Published var checkedAt: Date?
    var missingCache: (at: Double, paths: Set<String>) = (-10, [])
    /// Set at launch when missing movies were matched by name; shown once the window exists.
    var pendingRelinkNote: String?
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
