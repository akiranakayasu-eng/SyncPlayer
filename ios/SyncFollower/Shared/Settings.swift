import Foundation

/// How this Mac shows the picture. Saved per Mac (last used + named presets).
/// Coordinates are normalized to the output window: (0,0) bottom-left, (1,1) top-right.
struct DisplaySettings: Codable, Equatable {
    // Content transform inside the canvas
    var posX = 0.0, posY = 0.0          // moves the whole layer, in Screen widths/heights
    var scale = 1.0
    var rotation = 0.0                  // degrees, counter-clockwise
    /// The point scale and rotation turn about, as a place in the picture (u, v; 0...1 across the movie). nil = the middle
    /// of the four corners (Akira 2026-12-11, #392). Written only when it has been moved.
    var pivot: [Double]? = nil
    // Crop (mask) of the source picture, fraction of each side
    var cropL = 0.0, cropR = 0.0, cropT = 0.0, cropB = 0.0
    // Edge blend of 0.3.4 and before (kept only to read old files: the Screen's EdgeBlend now)
    var blendL = 0.0, blendR = 0.0, blendT = 0.0, blendB = 0.0
    var blendGamma = 2.2
    /// Feather: the cropped edge of the movie fades out over this fraction of the movie (0 = sharp).
    var feather = 0.0
    /// Corner pin: x,y for bottom-left, bottom-right, top-right, top-left. nil = fit the video in the window.
    var corners: [Double]? = nil
    /// Curved-surface mesh: (cols+1)*(rows+1) points, each an x,y offset added after the corner pin.
    var meshCols = 4, meshRows = 4
    var mesh: [Double] = []
    /// Bezier handles of the mesh (Akira 2026-12-02): per point four numbers, the curve's tangent along
    /// the columns (x, y) and along the rows (x, y), per mesh cell, in Screen widths/heights, added to
    /// the corner pin's own slope. Empty = smooth automatically (Catmull-Rom, as before). Each handle is
    /// smooth: its two ends mirror each other, like an Illustrator smooth point.
    var meshTan: [Double] = []
    /// The mesh follows the layer's Cut outline (Akira 2026-12-04): each point's place in the picture
    /// (u, v; per point two numbers, in the order of `mesh`), made from the outline whenever the Cut or
    /// the mesh size changes. Empty / switch off = the regular lattice, as before.
    var meshFitOn = false
    var meshFit: [Double] = []
    /// The mesh's moves (points and handles) from before the points were made to follow the outline,
    /// kept so "Release the fit" can bring them back (Akira 2026-12-05). Empty when there is nothing to bring back.
    var meshPre: [Double] = []
    var meshTanPre: [Double] = []
    var showGrid = false
    var screen = 0
    var fullscreen = false

    init() {}

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let d = DisplaySettings()
        posX = try c.decodeIfPresent(Double.self, forKey: .posX) ?? d.posX
        posY = try c.decodeIfPresent(Double.self, forKey: .posY) ?? d.posY
        scale = try c.decodeIfPresent(Double.self, forKey: .scale) ?? d.scale
        rotation = try c.decodeIfPresent(Double.self, forKey: .rotation) ?? d.rotation
        pivot = try c.decodeIfPresent([Double].self, forKey: .pivot)
        if pivot?.count != 2 { pivot = nil }
        cropL = try c.decodeIfPresent(Double.self, forKey: .cropL) ?? 0
        cropR = try c.decodeIfPresent(Double.self, forKey: .cropR) ?? 0
        cropT = try c.decodeIfPresent(Double.self, forKey: .cropT) ?? 0
        cropB = try c.decodeIfPresent(Double.self, forKey: .cropB) ?? 0
        blendL = try c.decodeIfPresent(Double.self, forKey: .blendL) ?? 0
        blendR = try c.decodeIfPresent(Double.self, forKey: .blendR) ?? 0
        blendT = try c.decodeIfPresent(Double.self, forKey: .blendT) ?? 0
        blendB = try c.decodeIfPresent(Double.self, forKey: .blendB) ?? 0
        blendGamma = try c.decodeIfPresent(Double.self, forKey: .blendGamma) ?? d.blendGamma
        feather = min(0.5, max(0, try c.decodeIfPresent(Double.self, forKey: .feather) ?? 0))
        corners = try c.decodeIfPresent([Double].self, forKey: .corners)
        meshCols = try c.decodeIfPresent(Int.self, forKey: .meshCols) ?? d.meshCols
        meshRows = try c.decodeIfPresent(Int.self, forKey: .meshRows) ?? d.meshRows
        mesh = try c.decodeIfPresent([Double].self, forKey: .mesh) ?? []
        meshTan = try c.decodeIfPresent([Double].self, forKey: .meshTan) ?? []
        meshFitOn = try c.decodeIfPresent(Bool.self, forKey: .meshFitOn) ?? false
        meshFit = try c.decodeIfPresent([Double].self, forKey: .meshFit) ?? []
        meshPre = try c.decodeIfPresent([Double].self, forKey: .meshPre) ?? []
        meshTanPre = try c.decodeIfPresent([Double].self, forKey: .meshTanPre) ?? []
        showGrid = try c.decodeIfPresent(Bool.self, forKey: .showGrid) ?? false
        screen = try c.decodeIfPresent(Int.self, forKey: .screen) ?? 0
        fullscreen = try c.decodeIfPresent(Bool.self, forKey: .fullscreen) ?? false
        if corners?.count != 8 { corners = nil }
        // Values from a hand-edited file: keep the mesh in the range the controls allow.
        if !(2...8).contains(meshCols) || !(2...8).contains(meshRows) { meshCols = d.meshCols; meshRows = d.meshRows; mesh = []; meshTan = []; meshFit = []; meshPre = []; meshTanPre = [] }
    }

    var meshPointCount: Int { (meshCols + 1) * (meshRows + 1) }

    /// Mesh offsets, always the right length.
    var meshOffsets: [Double] {
        mesh.count == meshPointCount * 2 ? mesh : Array(repeating: 0, count: meshPointCount * 2)
    }

    mutating func resetTransform() { posX = 0; posY = 0; scale = 1; rotation = 0; pivot = nil }
    mutating func resetCorners() { corners = nil }
    mutating func resetMesh() { mesh = []; meshTan = [] }
    /// Back to the automatic smooth curve (keeps the points).
    mutating func resetMeshTangents() { meshTan = [] }
    mutating func setMeshSize(_ n: Int) { meshCols = n; meshRows = n; mesh = []; meshTan = []; meshFit = []; meshPre = []; meshTanPre = [] }
    /// Switch on "the mesh follows the Slice": the current moves are kept aside and the points start from the outline.
    /// (The outline lattice itself is made by AppModel.refreshMeshFits.)
    mutating func startMeshFit() {
        guard !meshFitOn else { return }
        meshPre = mesh; meshTanPre = meshTan
        meshFitOn = true
        resetMesh()
    }
    /// Release the fit: back to the regular lattice with the moves it had before the fit (the points and handles).
    mutating func releaseMeshFit() {
        guard meshFitOn else { return }
        meshFitOn = false; meshFit = []
        mesh = meshPre.count == meshPointCount * 2 ? meshPre : []
        meshTan = meshTanPre.count == meshPointCount * 4 ? meshTanPre : []
        meshPre = []; meshTanPre = []
    }
    /// The shape-following lattice, only when the switch is on and it fits the mesh; nil = the regular one.
    var meshFitNodes: [Double]? { meshFitOn && meshFit.count == meshPointCount * 2 ? meshFit : nil }
    /// The handles, only when they fit the mesh; nil = automatic.
    var meshTangents: [Double]? { meshTan.count == meshPointCount * 4 ? meshTan : nil }
}
