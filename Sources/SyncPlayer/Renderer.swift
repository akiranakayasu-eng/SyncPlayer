import Foundation
import MetalKit
import AVFoundation
import CoreVideo
import CoreMedia
import ImageIO

/// How video frames reach the GPU. YUV (two planes, the decoder's own layout) is converted to
/// RGB in the shader, so no separate conversion pass is needed per frame. BGRA is kept for tests.
enum FrameFormat {
    /// Test: always ask for this layout (--bgra, --frames 420v / 422v / x422 / BGRA).
    static var forced: OSType?
    static var bgra: Bool {
        get { forced == kCVPixelFormatType_32BGRA }
        set { forced = newValue ? kCVPixelFormatType_32BGRA : nil }
    }
    static func code(_ s: String) -> OSType? {
        let b = Array(s.utf8)
        guard b.count == 4 else { return nil }
        return b.reduce(OSType(0)) { ($0 << 8) | OSType($1) }
    }

    /// Layouts to try, best first. ProRes 422 as 8-bit 4:2:2: on an M1 Air the 10-bit x422 was
    /// slower (65 against 86 frames/s for 4K x4), so x422 is only used with --frames x422.
    static func chain(forCodec c: FourCharCode?) -> [OSType] {
        if let f = forced { return [f] }
        var out: [OSType] = []
        switch c {
        case kCMVideoCodecType_AppleProRes422, kCMVideoCodecType_AppleProRes422HQ,
             kCMVideoCodecType_AppleProRes422LT, kCMVideoCodecType_AppleProRes422Proxy:
            out = [kCVPixelFormatType_422YpCbCr8BiPlanarVideoRange]
        case kCMVideoCodecType_AppleProRes4444, kCMVideoCodecType_AppleProRes4444XQ:
            out = [kCVPixelFormatType_444YpCbCr8BiPlanarVideoRange]
        default:
            break
        }
        out += [kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, kCVPixelFormatType_32BGRA]
        return out
    }
    static func name(_ t: OSType) -> String {
        let b = [24, 16, 8, 0].map { UInt8((t >> UInt32($0)) & 0xff) }
        return String(bytes: b, encoding: .ascii) ?? String(t)
    }

}

/// Metal objects shared by every view: device, pipeline (premultiplied alpha, so layers stack),
/// texture cache for video frames, and the grid's index buffer.
final class GPU {
    static let shared = GPU()

    let device: MTLDevice
    let queue: MTLCommandQueue
    let pipeline: MTLRenderPipelineState
    let cache: CVMetalTextureCache
    let blank: MTLTexture
    let indexBuffer: MTLBuffer
    let indexCount: Int
    static let N = 48   // grid subdivisions

    static let shader = """
    #include <metal_stdlib>
    using namespace metal;
    struct Out { float4 position [[position]]; float2 uv; float2 outPos; };
    struct U { float4 crop; float4 blend; float gamma; float grid; float hasTex; float opacity;
               float yuv; float mask; float feather; float pad2; float4 region; float cutm; float q1; float q2; float q3; };

    vertex Out vmain(uint vid [[vertex_id]], const device float4* v [[buffer(0)]]) {
        Out o;
        float2 p = v[vid].xy;
        o.position = float4(p * 2.0 - 1.0, 0.0, 1.0);
        o.uv = v[vid].zw;
        o.outPos = p;
        return o;
    }

    // Video-range Y'CbCr (8 bit) to RGB. m: 1 = BT.709, 2 = BT.601, 3 = BT.2020 (matrix only;
    // the picture is not tone-mapped, so HDR movies look flat).
    float3 toRGB(float y, float2 c, float m) {
        y = (y - 16.0 / 255.0) * (255.0 / 219.0);
        c = (c - 128.0 / 255.0) * (255.0 / 224.0);
        float3 rgb;
        if (m > 2.5)      rgb = float3(y + 1.4746 * c.y, y - 0.164553 * c.x - 0.571353 * c.y, y + 1.8814 * c.x);
        else if (m > 1.5) rgb = float3(y + 1.402 * c.y, y - 0.344136 * c.x - 0.714136 * c.y, y + 1.772 * c.x);
        else              rgb = float3(y + 1.5748 * c.y, y - 0.187324 * c.x - 0.468124 * c.y, y + 1.8556 * c.x);
        return saturate(rgb);
    }

    fragment float4 fmain(Out in [[stage_in]], texture2d<float> tex [[texture(0)]],
                          texture2d<float> chroma [[texture(1)]], texture2d<float> maskTex [[texture(2)]],
                          texture2d<float> cutTex [[texture(3)]], constant U& u [[buffer(0)]]) {
        constexpr sampler s(filter::linear, address::clamp_to_edge);
        // The preview's background (pad2: 1 = white, 2 = transparency grid; gamma = a square's side in pixels).
        if (u.pad2 > 0.5) {
            if (u.pad2 < 1.5) return float4(1.0, 1.0, 1.0, 1.0);
            float2 q = floor(in.position.xy / max(u.gamma, 1.0));
            float v = fmod(q.x + q.y, 2.0) < 0.5 ? 0.80 : 0.55;
            return float4(v, v, v, 1.0);
        }
        float2 uv = in.uv;
        // crop: x=L y=R z=T w=B (uv y points up). Cropped parts show what is behind.
        if (uv.x < u.crop.x || uv.x > 1.0 - u.crop.y || uv.y > 1.0 - u.crop.z || uv.y < u.crop.w) {
            discard_fragment();
        }
        float2 st = float2(uv.x, 1.0 - uv.y);
        // A Cut shows only its part of the movie frame (region: x, y, w, h from the top left).
        float2 vst = u.region.xy + st * u.region.zw;
        float4 c = float4(0.1, 0.1, 0.1, 1);
        float ca = 1.0;
        if (u.hasTex > 0.5) {
            if (u.yuv > 0.5) {
                c = float4(toRGB(tex.sample(s, vst).r, chroma.sample(s, vst).rg, u.yuv), 1.0);
            } else {
                // HAP textures are padded to a multiple of 4 (q2, q3 = the picture's share of the texture).
                c = tex.sample(s, u.q2 > 0.0 ? vst * float2(u.q2, u.q3) : vst);
                if (u.q1 > 1.5) {            // HAP Q: scaled YCoCg stored in a DXT5 texture
                    float sc = c.b * (255.0 / 8.0) + 1.0;
                    float co = (c.r - 0.50196078431373) / sc;
                    float cg = (c.g - 0.50196078431373) / sc;
                    c = float4(c.a + co - cg, c.a + cg, c.a - co - cg, 1.0);
                } else if (u.q1 > 0.5) {     // HAP Alpha: the alpha channel of the picture
                    ca = c.a;
                }
            }
        }
        if (u.grid > 0.5) {
            float2 g = uv * 10.0;
            float2 d = abs(fract(g - 0.5) - 0.5) / max(fwidth(g), float2(1e-5));
            float line = 1.0 - min(min(d.x, d.y), 1.0);
            float2 dc = abs(uv - 0.5) / max(fwidth(uv), float2(1e-5));
            float center = 1.0 - min(min(dc.x, dc.y) / 2.0, 1.0);
            float diag = 1.0 - min(min(abs(uv.x - uv.y), abs(uv.x + uv.y - 1.0)) / max(fwidth(uv.x) * 1.5, 1e-5), 1.0);
            c.rgb = mix(c.rgb, float3(1.0), max(line, diag) * 0.85);
            c.rgb = mix(c.rgb, float3(1.0, 0.2, 0.2), center);
        }
        float f = 1.0;
        // Feather: the cropped edge of the movie fades out (a layer's own edge, not the Screen's).
        if (u.feather > 0.0) {
            float dx = min(uv.x - u.crop.x, 1.0 - u.crop.y - uv.x);
            float dy = min(uv.y - u.crop.w, 1.0 - u.crop.z - uv.y);
            f *= smoothstep(0.0, u.feather, dx) * smoothstep(0.0, u.feather, dy);
        }
        // Edge blend: the Screen's edges (where projectors overlap), the same for every layer on it.
        float2 p = in.outPos;
        float ig = 1.0 / max(u.gamma, 0.1);
        if (u.blend.x > 0.0) f *= pow(smoothstep(0.0, 1.0, clamp(p.x / u.blend.x, 0.0, 1.0)), ig);
        if (u.blend.y > 0.0) f *= pow(smoothstep(0.0, 1.0, clamp((1.0 - p.x) / u.blend.y, 0.0, 1.0)), ig);
        if (u.blend.z > 0.0) f *= pow(smoothstep(0.0, 1.0, clamp((1.0 - p.y) / u.blend.z, 0.0, 1.0)), ig);
        if (u.blend.w > 0.0) f *= pow(smoothstep(0.0, 1.0, clamp(p.y / u.blend.w, 0.0, 1.0)), ig);
        // Premultiplied: over black this is the same as darkening; over another layer it fades into it.
        // Mask image over the whole movie frame: white shows, black hides (mask 2 = swapped).
        if (u.mask > 0.5) {
            float4 mk = maskTex.sample(s, vst);   // the mask image lies over the whole movie frame
            float m = dot(mk.rgb, float3(0.2126, 0.7152, 0.0722));   // premultiplied: clear = black
            f *= u.mask > 1.5 ? 1.0 - m : m;
        }
        // A Cut's outline (its own picture's coordinates): white inside. It works together with a mask image.
        if (u.cutm > 0.5) {
            float4 ck = cutTex.sample(s, st);
            f *= dot(ck.rgb, float3(0.2126, 0.7152, 0.0722));
        }
        float a = clamp(u.opacity, 0.0, 1.0) * f * ca;
        return float4(c.rgb * a, a);
    }
    """

    private init?() {
        guard let dev = MTLCreateSystemDefaultDevice(), let q = dev.makeCommandQueue() else { return nil }
        device = dev
        queue = q
        do {
            let lib = try dev.makeLibrary(source: GPU.shader, options: nil)
            let desc = MTLRenderPipelineDescriptor()
            desc.vertexFunction = lib.makeFunction(name: "vmain")
            desc.fragmentFunction = lib.makeFunction(name: "fmain")
            let ca = desc.colorAttachments[0]!
            ca.pixelFormat = .bgra8Unorm
            ca.isBlendingEnabled = true
            ca.rgbBlendOperation = .add
            ca.alphaBlendOperation = .add
            ca.sourceRGBBlendFactor = .one
            ca.sourceAlphaBlendFactor = .one
            ca.destinationRGBBlendFactor = .oneMinusSourceAlpha
            ca.destinationAlphaBlendFactor = .oneMinusSourceAlpha
            pipeline = try dev.makeRenderPipelineState(descriptor: desc)
        } catch {
            print("Metal setup failed: \(error)")
            return nil
        }
        var c: CVMetalTextureCache?
        CVMetalTextureCacheCreate(nil, nil, dev, nil, &c)
        guard let c else { return nil }
        cache = c
        let td = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: 1, height: 1, mipmapped: false)
        guard let b = dev.makeTexture(descriptor: td) else { return nil }
        blank = b
        let N = GPU.N
        var idx: [UInt32] = []
        idx.reserveCapacity(N * N * 6)
        for j in 0..<N {
            for i in 0..<N {
                let a = UInt32(j * (N + 1) + i), b = a + 1, c = a + UInt32(N + 1), d = c + 1
                idx += [a, b, d, a, d, c]
            }
        }
        guard let ib = dev.makeBuffer(bytes: idx, length: idx.count * 4) else { return nil }
        indexBuffer = ib
        indexCount = idx.count
    }

    /// Mask images by path, loaded once and loaded again when the file changes (checked every 2 s).
    private var masks: [String: (tex: MTLTexture?, date: Date?, checked: Double)] = [:]

    func mask(_ path: String) -> MTLTexture? {
        let now = CACurrentMediaTime()
        if let m = masks[path], now - m.checked < 2 { return m.tex }
        let date = (try? FileManager.default.attributesOfItem(atPath: path))?[.modificationDate] as? Date
        if let m = masks[path], m.date == date { masks[path]?.checked = now; return m.tex }
        var tex: MTLTexture?
        var stamp = date
        if date != nil {
            tex = GPU.loadMask(path, device: device)
            if tex == nil {
                print("mask: cannot read \(path)"); fflush(stdout)
                // Perhaps caught half-written: keep the last good picture and try again in 2 s.
                if let old = masks[path]?.tex { tex = old; stamp = nil }
            }
        }
        if masks.count > 32 { masks.removeAll() }
        masks[path] = (tex, stamp, now)
        return tex
    }

    /// The outline of a Cut as a mask picture (white inside), made again when the outline changes.
    private var cutMasks: [String: (key: String, tex: MTLTexture?)] = [:]

    func cutMask(_ cut: Cut, video: Double) -> MTLTexture? {
        let key = cut.shapeKey
        guard !key.isEmpty else { return nil }
        let full = key + String(format: "|%.3f", cut.aspect(video: video))
        if let m = cutMasks[cut.id], m.key == full { return m.tex }
        let a = max(0.05, min(20, cut.aspect(video: video)))
        let w = a >= 1 ? 1024 : max(16, Int(1024 * a)), h = a >= 1 ? max(16, Int(1024 / a)) : 1024
        var tex: MTLTexture?
        if let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                               space: CGColorSpaceCreateDeviceRGB(),
                               bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) {
            ctx.setShouldAntialias(true)
            ctx.setFillColor(CGColor(red: cut.invert ? 1 : 0, green: cut.invert ? 1 : 0, blue: cut.invert ? 1 : 0, alpha: 1))
            ctx.fill(CGRect(x: 0, y: 0, width: w, height: h))
            ctx.setFillColor(CGColor(red: cut.invert ? 0 : 1, green: cut.invert ? 0 : 1, blue: cut.invert ? 0 : 1, alpha: 1))
            for pts in cut.closedPaths {   // every closed path shows (their union); open paths do not cut
                ctx.addPath(GPU.outline(pts, w: Double(w), h: Double(h)))
                ctx.fillPath()
            }
            if let data = ctx.data {
                let td = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: w, height: h, mipmapped: false)
                td.usage = .shaderRead
                if let t = device.makeTexture(descriptor: td) {
                    t.replace(region: MTLRegionMake2D(0, 0, w, h), mipmapLevel: 0, withBytes: data, bytesPerRow: w * 4)
                    tex = t
                }
            }
        }
        if cutMasks.count > 64 { cutMasks.removeAll() }
        cutMasks[cut.id] = (full, tex)
        return tex
    }

    /// The closed outline (corners are straight, handles make curves) in a w × h picture, top left first.
    static func outline(_ pts: [CutPoint], w: Double, h: Double) -> CGPath {
        let path = CGMutablePath()
        guard pts.count >= 3 else { return path }
        func P(_ x: Double, _ y: Double) -> CGPoint { CGPoint(x: x * w, y: (1 - y) * h) }
        path.move(to: P(pts[0].x, pts[0].y))
        for i in pts.indices {
            let a = pts[i], b = pts[(i + 1) % pts.count]
            let c1 = a.hasOut ? P(a.ox!, a.oy!) : P(a.x, a.y)
            let c2 = b.hasIn ? P(b.ix!, b.iy!) : P(b.x, b.y)
            path.addCurve(to: P(b.x, b.y), control1: c1, control2: c2)
        }
        path.closeSubpath()
        return path
    }

    /// For the status: false when the mask file is missing or could not be read.
    func maskReady(_ path: String) -> Bool? { masks[path].map { $0.tex != nil } }

    /// Any image file as RGBA (8 bit, gray kept as gray), so the shader reads every kind the same way.
    static func loadMask(_ path: String, device: MTLDevice) -> MTLTexture? {
        guard let src = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
              let img = CGImageSourceCreateImageAtIndex(src, 0, nil) else { return nil }
        let w = img.width, h = img.height
        guard w > 0, h > 0, w <= 16384, h <= 16384,
              let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                                  space: CGColorSpaceCreateDeviceRGB(),
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        ctx.draw(img, in: CGRect(x: 0, y: 0, width: w, height: h))
        guard let data = ctx.data else { return nil }
        let td = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: w, height: h, mipmapped: false)
        td.usage = .shaderRead
        guard let t = device.makeTexture(descriptor: td) else { return nil }
        t.replace(region: MTLRegionMake2D(0, 0, w, h), mipmapLevel: 0, withBytes: data, bytesPerRow: w * 4)
        return t
    }

    /// Grid vertices (output x,y + source u,v) for one layer's look.
    func vertices(_ s: DisplaySettings, viewAspect: Double, videoAspect: Double) -> MTLBuffer? {
        let N = GPU.N
        let q = Warp.corners(s, viewAspect: viewAspect, videoAspect: videoAspect)
        let H = Warp.Homography(q), P = Warp.Place(s, corners: q, viewAspect: viewAspect)
        let m = s.meshOffsets
        var verts: [SIMD4<Float>] = []
        verts.reserveCapacity((N + 1) * (N + 1))
        for j in 0...N {
            for i in 0...N {
                let u = Double(i) / Double(N), v = Double(j) / Double(N)
                // The movie fills the layer; position, scale and rotation move the layer on the Screen.
                let o = P.map(Warp.output(s, H, m, u, v))
                let c = Warp.canvas(s, u, v)   // the picture's own (u, v): the same, or following a Cut's shape
                verts.append(SIMD4(Float(o.x), Float(o.y), Float(c.x), Float(c.y)))
            }
        }
        return device.makeBuffer(bytes: verts, length: verts.count * MemoryLayout<SIMD4<Float>>.stride)
    }
}

/// The latest video frame of one clip, shared by every view that shows the clip.
/// Timing is untouched: the frame for "now" is taken from the node's active player.
final class FrameSource {
    let node: SyncNode
    /// BGRA: the picture. YUV: the Y plane; chromaTexture holds CbCr.
    private(set) var texture: CVMetalTexture?
    private(set) var chromaTexture: CVMetalTexture?
    /// 0 = BGRA, 1 = BT.709, 2 = BT.601, 3 = BT.2020 (for the shader).
    private(set) var yuvMatrix: Float = 0
    private(set) var aspect = 0.0
    /// Pixel format of the last frame, as four letters (e.g. 420v, 422v, BGRA).
    private(set) var format = "-"
    private var lastFrameAt = -1.0
    private var waitSince = -1.0
    /// True once a layout gave no frames and the next one was used (shown in the status).
    private(set) var fellBack = false
    /// True when even the last layout gave no frames (shown in the status).
    private(set) var gaveUp = false

    init(node: SyncNode) { self.node = node }

    // Load check: frames shown and frames skipped (a gap larger than one frame in the movie's time).
    private(set) var framesShown = 0
    private(set) var framesDropped = 0
    /// Start the shown / dropped counts again (the Clear button over the detailed status).
    func resetCounts() { framesShown = 0; framesDropped = 0 }
    private var lastShown = -1.0

    private func count(_ t: Double) {
        guard t.isFinite else { return }
        framesShown += 1
        let fd = node.frameDuration
        if lastShown >= 0, fd > 0 {
            let gap = t - lastShown
            // Ignore loop points, jumps and restarts.
            if gap > fd * 1.5 && gap < 0.5 { framesDropped += Int((gap / fd).rounded()) - 1 }
        }
        lastShown = t
    }

    /// HAP: the compressed texture itself, 0 = RGB, 1 = with alpha, 2 = YCoCg (HAP Q), and the picture's
    /// share of the padded texture.
    private(set) var hapTexture: MTLTexture?
    private(set) var hapMode: Float = 0
    private(set) var hapScale = SIMD2<Float>(0, 0)

    private func fetchHap(_ g: HapFrames, now: Double) {
        let m = g.movie
        aspect = Double(m.width) / Double(m.height)
        format = "HAP"
        texture = nil; chromaTexture = nil; yuvMatrix = 0
        hapMode = m.kind == .dxt1 ? 0 : (m.kind == .dxt5 ? 1 : 2)
        hapScale = SIMD2<Float>(Float(m.width) / Float(m.paddedWidth), Float(m.height) / Float(m.paddedHeight))
        let i = m.frameIndex(at: node.expectedMedia(atLocal: now) ?? 0)
        guard let tex = g.texture(frame: i) else { return }
        hapTexture = tex
        lastFrameAt = now
        count(m.time(ofFrame: i))
    }

    func fetch(now: Double) {
        guard let gpu = GPU.shared else { return }
        if let g = node.hap { fetchHap(g, now: now); return }
        guard node.outputs.count == 2 else { return }
        let out = node.outputs[node.displayIndex(atLocal: now)]
        let t = out.itemTime(forHostTime: now)
        guard out.hasNewPixelBuffer(forItemTime: t) else {
            // No frame at all in this layout after 6 s of playing: try the next layout. Counted
            // only while the player runs (a stopped follower without a master gets no frames).
            if node.ready, lastFrameAt < node.outputsSince, node.player.rate != 0 {
                if waitSince < node.outputsSince { waitSince = now }
                if now - waitSince > 6 && !gaveUp {
                    let tried = FrameFormat.name(node.currentFormat ?? 0)
                    if node.useNextFormat() {
                        print("frames: no frame as \(tried) after 6 s of playing, trying \(FrameFormat.name(node.currentFormat ?? 0))")
                        fellBack = true
                    } else {
                        print("frames: no frame as \(tried) after 6 s of playing, no other layout left")
                        gaveUp = true
                    }
                    fflush(stdout)
                }
            } else if node.player.rate == 0 {
                waitSince = now   // restart the count when playing starts
            }
            return
        }
        lastFrameAt = now
        gaveUp = false   // a late frame did come
        var shown = CMTime.invalid
        guard let pb = out.copyPixelBuffer(forItemTime: t, itemTimeForDisplay: &shown) else { return }
        count(shown.seconds)
        let w = CVPixelBufferGetWidth(pb), h = CVPixelBufferGetHeight(pb)
        format = FrameFormat.name(CVPixelBufferGetPixelFormatType(pb))
        if h > 0 { aspect = Double(w) / Double(h) }
        if CVPixelBufferGetPlaneCount(pb) >= 2 {
            // 10-bit layouts keep each value in the top bits of 16, so the same math applies.
            let wide = CVPixelBufferGetPixelFormatType(pb) == kCVPixelFormatType_422YpCbCr10BiPlanarVideoRange
                    || CVPixelBufferGetPixelFormatType(pb) == kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange
            var y: CVMetalTexture?, c: CVMetalTexture?
            CVMetalTextureCacheCreateTextureFromImage(nil, gpu.cache, pb, nil, wide ? .r16Unorm : .r8Unorm,
                                                      CVPixelBufferGetWidthOfPlane(pb, 0), CVPixelBufferGetHeightOfPlane(pb, 0), 0, &y)
            CVMetalTextureCacheCreateTextureFromImage(nil, gpu.cache, pb, nil, wide ? .rg16Unorm : .rg8Unorm,
                                                      CVPixelBufferGetWidthOfPlane(pb, 1), CVPixelBufferGetHeightOfPlane(pb, 1), 1, &c)
            guard y != nil, c != nil else { return }
            texture = y; chromaTexture = c
            // The movie's matrix; without one, SD (below 720 lines) is BT.601 and the rest BT.709.
            let m = CVBufferCopyAttachment(pb, kCVImageBufferYCbCrMatrixKey, nil) as? String
            if m == (kCVImageBufferYCbCrMatrix_ITU_R_601_4 as String) {
                yuvMatrix = 2
            } else if m == (kCVImageBufferYCbCrMatrix_ITU_R_2020 as String) {
                yuvMatrix = 3
            } else if m == (kCVImageBufferYCbCrMatrix_ITU_R_709_2 as String)
                        || m == (kCVImageBufferYCbCrMatrix_SMPTE_240M_1995 as String) {   // 240M is close to 709
                yuvMatrix = 1
            } else {
                yuvMatrix = h < 720 ? 2 : 1
            }
        } else {
            var tex: CVMetalTexture?
            CVMetalTextureCacheCreateTextureFromImage(nil, gpu.cache, pb, nil, .bgra8Unorm, w, h, 0, &tex)
            guard tex != nil else { return }
            texture = tex; chromaTexture = nil; yuvMatrix = 0
        }
    }

    var mtlTexture: MTLTexture? { hapTexture ?? texture.flatMap { CVMetalTextureGetTexture($0) } }
    var mtlChroma: MTLTexture? { chromaTexture.flatMap { CVMetalTextureGetTexture($0) } }
}

/// Draws an output's layers into one MTKView (an output window or the preview).
final class OutputRenderer: NSObject, MTKViewDelegate {
    /// Supplied by the controller: the layers to draw (back to front) and each clip's frames.
    var layers: () -> [Layer] = { [] }
    var frames: (String) -> FrameSource? = { _ in nil }
    /// The Cut a layer shows (nil = the whole movie).
    var cutOf: (Layer) -> Cut? = { _ in nil }
    /// The Screen's edge blend (nil = none).
    var blend: () -> EdgeBlend? = { nil }
    private(set) var viewAspect = 16.0 / 9.0
    /// Frames drawn in the last full second (load check).
    private(set) var drawRate = 0.0
    private var drawCount = 0
    private var drawSince = CACurrentMediaTime()

    /// The preview's background behind the layers: 0 black, 1 white, 2 transparency grid.
    var background = 0
    private var bgBuffer: (aspect: Double, buf: MTLBuffer)?
    private struct Key: Equatable { var look: DisplaySettings; var view: Double; var video: Double }
    private var buffers: [String: (key: Key, buf: MTLBuffer)] = [:]

    init?(view: MTKView, fps: Int) {
        guard let gpu = GPU.shared else { return nil }
        super.init()
        view.device = gpu.device
        view.colorPixelFormat = .bgra8Unorm
        view.clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 1)
        view.delegate = self
        view.preferredFramesPerSecond = fps
        let s = view.drawableSize
        if s.height > 0 { viewAspect = Double(s.width / s.height) }
    }

    func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {
        if size.height > 0 { viewAspect = Double(size.width / size.height) }
    }

    private func buffer(for l: Layer, video: Double, cut: Cut? = nil) -> MTLBuffer? {
        // The shape of the picture a layer places: the movie, or the part a Cut takes of it.
        let v = (cut != nil && video > 0) ? cut!.aspect(video: video) : video
        let k = Key(look: l.look, view: viewAspect, video: v)
        if let c = buffers[l.id], c.key == k { return c.buf }
        guard let b = GPU.shared?.vertices(l.look, viewAspect: viewAspect, videoAspect: v) else { return nil }
        buffers[l.id] = (k, b)
        return b
    }

    func draw(in view: MTKView) {
        guard let gpu = GPU.shared, let rpd = view.currentRenderPassDescriptor, let drawable = view.currentDrawable,
              let cb = gpu.queue.makeCommandBuffer(), let enc = cb.makeRenderCommandEncoder(descriptor: rpd) else { return }
        let now = CACurrentMediaTime()
        drawCount += 1
        if now - drawSince >= 1 { drawRate = Double(drawCount) / (now - drawSince); drawCount = 0; drawSince = now }
        let ls = layers().filter { $0.visible && $0.opacity > 0 }
        let eb = blend() ?? EdgeBlend()
        var keep: [CVMetalTexture] = []
        enc.setRenderPipelineState(gpu.pipeline)
        if background > 0 {
            // A full-view quad first: the default look fills the view when the movie has the view's aspect.
            if bgBuffer?.aspect != viewAspect, let b = gpu.vertices(DisplaySettings(), viewAspect: viewAspect, videoAspect: viewAspect) { bgBuffer = (viewAspect, b) }
            if let bg = bgBuffer {
                var u = [Float](repeating: 0, count: 16)
                u[8] = Float(8 * (view.window?.backingScaleFactor ?? 2))   // gamma slot: a square's side in pixels
                u[11] = 1                                                    // opacity
                u[15] = Float(background)
                enc.setVertexBuffer(bg.buf, offset: 0, index: 0)
                enc.setFragmentBytes(&u, length: u.count * 4, index: 0)
                enc.setFragmentTexture(gpu.blank, index: 0)
                enc.setFragmentTexture(gpu.blank, index: 1)
                enc.setFragmentTexture(gpu.blank, index: 2)
                enc.setFragmentTexture(gpu.blank, index: 3)
                enc.drawIndexedPrimitives(type: .triangle, indexCount: gpu.indexCount, indexType: .uint32,
                                          indexBuffer: gpu.indexBuffer, indexBufferOffset: 0)
            }
        }
        for l in ls {
            let fs = frames(l.clipID)
            fs?.fetch(now: now)
            let cut = cutOf(l)
            guard let vb = buffer(for: l, video: fs?.aspect ?? 0, cut: cut) else { continue }
            let tex = fs?.mtlTexture
            let chroma = fs?.mtlChroma
            if let t = fs?.texture { keep.append(t) }
            if let t = fs?.chromaTexture { keep.append(t) }
            let s = l.look
            // A Cut's outline and a layer's own mask image both apply (Akira 2026-12-04: the Cut must show
            // even when the layer has a mask image).
            let cutTex = cut.flatMap { gpu.cutMask($0, video: fs?.aspect ?? 0) }
            let maskTex = l.mask.flatMap { gpu.mask($0) }
            let reg: [Float] = cut.map { [Float($0.x), Float($0.y), Float($0.w), Float($0.h)] } ?? [0, 0, 1, 1]
            let maskMode: Float = maskTex == nil ? 0 : (l.maskInvert ? 2 : 1)
            let yuv: Float = chroma == nil ? 0 : (fs?.yuvMatrix ?? 0)
            let hasTex: Float = tex == nil ? 0 : 1
            let grid: Float = s.showGrid ? 1 : 0
            var u = [Float](repeating: 0, count: 24)
            u[0] = Float(s.cropL); u[1] = Float(s.cropR); u[2] = Float(s.cropT); u[3] = Float(s.cropB)
            u[4] = Float(eb.l); u[5] = Float(eb.r); u[6] = Float(eb.t); u[7] = Float(eb.b)
            u[8] = Float(eb.gamma); u[9] = grid; u[10] = hasTex; u[11] = Float(l.opacity)
            u[12] = yuv; u[13] = maskMode; u[14] = Float(s.feather); u[15] = 0
            u[16] = reg[0]; u[17] = reg[1]; u[18] = reg[2]; u[19] = reg[3]
            u[20] = cutTex == nil ? 0 : 1
            if let f = fs, f.hapTexture != nil { u[21] = f.hapMode; u[22] = f.hapScale.x; u[23] = f.hapScale.y }
            enc.setVertexBuffer(vb, offset: 0, index: 0)
            enc.setFragmentBytes(&u, length: u.count * 4, index: 0)
            enc.setFragmentTexture(tex ?? gpu.blank, index: 0)
            enc.setFragmentTexture(chroma ?? gpu.blank, index: 1)
            enc.setFragmentTexture(maskTex ?? gpu.blank, index: 2)
            enc.setFragmentTexture(cutTex ?? gpu.blank, index: 3)
            enc.drawIndexedPrimitives(type: .triangle, indexCount: gpu.indexCount, indexType: .uint32,
                                      indexBuffer: gpu.indexBuffer, indexBufferOffset: 0)
        }
        enc.endEncoding()
        if buffers.count > ls.count + 4 {
            let ids = Set(ls.map(\.id))
            buffers = buffers.filter { ids.contains($0.key) }
        }
        cb.addCompletedHandler { _ in _ = keep }
        cb.present(drawable)
        cb.commit()
    }
}
