import SwiftUI
import MetalKit
import AVFoundation
import CoreVideo
import ImageIO

/// iOS rendering parity with the Mac (Renderer.swift): every layer of the Screen is drawn on the GPU with its own
/// position / scale / rotation, crop, feather, mask image, Slice, corner pin and mesh warp, and the Screen's edge
/// blend, stacked back to front. View only: nothing here is edited on the iOS device (the master edits).
/// The shader and the grid are the Mac's (HAP is left out); the geometry is the Shared Warp.swift.

/// The newest frame of one clip as Metal textures (YUV planes, converted in the shader), from an AVPlayerItemVideoOutput.
final class VideoTap {
    private let output: AVPlayerItemVideoOutput
    private(set) var y: CVMetalTexture?
    private(set) var c: CVMetalTexture?
    /// 0 = none, 1 = BT.709, 2 = BT.601, 3 = BT.2020
    private(set) var matrix: Float = 0
    private(set) var aspect = 0.0
    private(set) var shown = 0

    init?(player: AVPlayer) {
        guard let item = player.currentItem else { return nil }
        output = AVPlayerItemVideoOutput(pixelBufferAttributes: [
            kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
            kCVPixelBufferMetalCompatibilityKey as String: true])
        item.add(output)
    }

    func fetch(_ gpu: StageGPU, hostNow: Double) {
        let t = output.itemTime(forHostTime: hostNow)
        guard output.hasNewPixelBuffer(forItemTime: t),
              let pb = output.copyPixelBuffer(forItemTime: t, itemTimeForDisplay: nil),
              CVPixelBufferGetPlaneCount(pb) >= 2 else { return }
        let w = CVPixelBufferGetWidth(pb), h = CVPixelBufferGetHeight(pb)
        var yt: CVMetalTexture?, ct: CVMetalTexture?
        CVMetalTextureCacheCreateTextureFromImage(nil, gpu.cache, pb, nil, .r8Unorm,
                                                  CVPixelBufferGetWidthOfPlane(pb, 0), CVPixelBufferGetHeightOfPlane(pb, 0), 0, &yt)
        CVMetalTextureCacheCreateTextureFromImage(nil, gpu.cache, pb, nil, .rg8Unorm,
                                                  CVPixelBufferGetWidthOfPlane(pb, 1), CVPixelBufferGetHeightOfPlane(pb, 1), 1, &ct)
        guard yt != nil, ct != nil else { return }
        y = yt; c = ct; shown += 1
        if h > 0 { aspect = Double(w) / Double(h) }
        let m = CVBufferCopyAttachment(pb, kCVImageBufferYCbCrMatrixKey, nil) as? String
        if m == (kCVImageBufferYCbCrMatrix_ITU_R_601_4 as String) { matrix = 2 }
        else if m == (kCVImageBufferYCbCrMatrix_ITU_R_2020 as String) { matrix = 3 }
        else if m == (kCVImageBufferYCbCrMatrix_ITU_R_709_2 as String) { matrix = 1 }
        else { matrix = h < 720 ? 2 : 1 }
    }
}

/// Metal objects shared by every Stage view.
final class StageGPU {
    static let shared = StageGPU()
    let device: MTLDevice
    let queue: MTLCommandQueue
    let pipeline: MTLRenderPipelineState
    let cache: CVMetalTextureCache
    let blank: MTLTexture
    let indexBuffer: MTLBuffer
    let indexCount: Int
    static let N = 48

    // The Mac's shader (Sources/SyncPlayer/Renderer.swift) without HAP.
    static let shader = """
    #include <metal_stdlib>
    using namespace metal;
    struct Out { float4 position [[position]]; float2 uv; float2 outPos; };
    struct U { float4 crop; float4 blend; float gamma; float grid; float hasTex; float opacity;
               float yuv; float mask; float feather; float pad2; float4 region; float cutm; float q1; float q2; float q3; };
    vertex Out vmain(uint vid [[vertex_id]], const device float4* v [[buffer(0)]]) {
        Out o; float2 p = v[vid].xy;
        o.position = float4(p * 2.0 - 1.0, 0.0, 1.0); o.uv = v[vid].zw; o.outPos = p; return o;
    }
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
        float2 uv = in.uv;
        if (uv.x < u.crop.x || uv.x > 1.0 - u.crop.y || uv.y > 1.0 - u.crop.z || uv.y < u.crop.w) discard_fragment();
        float2 st = float2(uv.x, 1.0 - uv.y);
        float2 vst = u.region.xy + st * u.region.zw;
        float4 c = float4(0.1, 0.1, 0.1, 1);
        if (u.hasTex > 0.5 && u.yuv > 0.5) c = float4(toRGB(tex.sample(s, vst).r, chroma.sample(s, vst).rg, u.yuv), 1.0);
        float f = 1.0;
        if (u.feather > 0.0) {
            float dx = min(uv.x - u.crop.x, 1.0 - u.crop.y - uv.x);
            float dy = min(uv.y - u.crop.w, 1.0 - u.crop.z - uv.y);
            f *= smoothstep(0.0, u.feather, dx) * smoothstep(0.0, u.feather, dy);
        }
        float2 p = in.outPos;
        float ig = 1.0 / max(u.gamma, 0.1);
        if (u.blend.x > 0.0) f *= pow(smoothstep(0.0, 1.0, clamp(p.x / u.blend.x, 0.0, 1.0)), ig);
        if (u.blend.y > 0.0) f *= pow(smoothstep(0.0, 1.0, clamp((1.0 - p.x) / u.blend.y, 0.0, 1.0)), ig);
        if (u.blend.z > 0.0) f *= pow(smoothstep(0.0, 1.0, clamp((1.0 - p.y) / u.blend.z, 0.0, 1.0)), ig);
        if (u.blend.w > 0.0) f *= pow(smoothstep(0.0, 1.0, clamp(p.y / u.blend.w, 0.0, 1.0)), ig);
        if (u.mask > 0.5) {
            float4 mk = maskTex.sample(s, vst);
            float m = dot(mk.rgb, float3(0.2126, 0.7152, 0.0722));
            f *= u.mask > 1.5 ? 1.0 - m : m;
        }
        if (u.cutm > 0.5) {
            float4 ck = cutTex.sample(s, st);
            f *= dot(ck.rgb, float3(0.2126, 0.7152, 0.0722));
        }
        float a = clamp(u.opacity, 0.0, 1.0) * f;
        return float4(c.rgb * a, a);
    }
    """

    private init?() {
        guard let dev = MTLCreateSystemDefaultDevice(), let q = dev.makeCommandQueue() else { return nil }
        device = dev; queue = q
        do {
            let lib = try dev.makeLibrary(source: StageGPU.shader, options: nil)
            let desc = MTLRenderPipelineDescriptor()
            desc.vertexFunction = lib.makeFunction(name: "vmain")
            desc.fragmentFunction = lib.makeFunction(name: "fmain")
            let ca = desc.colorAttachments[0]!
            ca.pixelFormat = .bgra8Unorm
            ca.isBlendingEnabled = true
            ca.rgbBlendOperation = .add; ca.alphaBlendOperation = .add
            ca.sourceRGBBlendFactor = .one; ca.sourceAlphaBlendFactor = .one
            ca.destinationRGBBlendFactor = .oneMinusSourceAlpha; ca.destinationAlphaBlendFactor = .oneMinusSourceAlpha
            pipeline = try dev.makeRenderPipelineState(descriptor: desc)
        } catch { print("Metal setup failed: \(error)"); return nil }
        var c: CVMetalTextureCache?
        CVMetalTextureCacheCreate(nil, nil, dev, nil, &c)
        guard let c else { return nil }
        cache = c
        let td = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: 1, height: 1, mipmapped: false)
        guard let b = dev.makeTexture(descriptor: td) else { return nil }
        blank = b
        let N = StageGPU.N
        var idx: [UInt32] = []
        for j in 0..<N { for i in 0..<N {
            let a = UInt32(j * (N + 1) + i), b = a + 1, c = a + UInt32(N + 1), d = c + 1
            idx += [a, b, d, a, d, c]
        } }
        guard let ib = dev.makeBuffer(bytes: idx, length: idx.count * 4) else { return nil }
        indexBuffer = ib; indexCount = idx.count
    }

    /// Grid vertices (output x,y + source u,v) for one layer's look.
    func vertices(_ s: DisplaySettings, viewAspect: Double, videoAspect: Double) -> MTLBuffer? {
        let N = StageGPU.N
        let q = Warp.corners(s, viewAspect: viewAspect, videoAspect: videoAspect)
        let H = Warp.Homography(q), P = Warp.Place(s, corners: q, viewAspect: viewAspect)
        let m = s.meshOffsets
        var verts: [SIMD4<Float>] = []
        verts.reserveCapacity((N + 1) * (N + 1))
        for j in 0...N { for i in 0...N {
            let u = Double(i) / Double(N), v = Double(j) / Double(N)
            let o = P.map(Warp.output(s, H, m, u, v))
            let c = Warp.canvas(s, u, v)
            verts.append(SIMD4(Float(o.x), Float(o.y), Float(c.x), Float(c.y)))
        } }
        return device.makeBuffer(bytes: verts, length: verts.count * MemoryLayout<SIMD4<Float>>.stride)
    }

    private func texture(from ctx: CGContext, _ w: Int, _ h: Int) -> MTLTexture? {
        guard let data = ctx.data else { return nil }
        let td = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: w, height: h, mipmapped: false)
        td.usage = .shaderRead
        guard let t = device.makeTexture(descriptor: td) else { return nil }
        t.replace(region: MTLRegionMake2D(0, 0, w, h), mipmapLevel: 0, withBytes: data, bytesPerRow: w * 4)
        return t
    }

    private func context(_ w: Int, _ h: Int) -> CGContext? {
        CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                  space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    }

    private var masks: [String: MTLTexture?] = [:]
    func mask(_ url: URL) -> MTLTexture? {
        if let m = masks[url.path] { return m }
        var tex: MTLTexture?
        if let src = CGImageSourceCreateWithURL(url as CFURL, nil), let img = CGImageSourceCreateImageAtIndex(src, 0, nil),
           img.width > 0, img.height > 0, img.width <= 8192, img.height <= 8192,
           let ctx = context(img.width, img.height) {
            ctx.draw(img, in: CGRect(x: 0, y: 0, width: img.width, height: img.height))
            tex = texture(from: ctx, img.width, img.height)
        }
        if masks.count > 16 { masks.removeAll() }
        masks[url.path] = tex
        return tex
    }

    /// A Slice's outline as a picture (white inside), made again when the outline changes.
    private var cutMasks: [String: (key: String, tex: MTLTexture?)] = [:]
    func cutMask(_ id: String, _ cut: ShowFile.Cut, aspect: Double) -> MTLTexture? {
        guard !cut.paths.isEmpty else { return nil }
        let key = "\(cut.paths)|\(cut.invert)|\(Int(aspect * 1000))"
        if let m = cutMasks[id], m.key == key { return m.tex }
        let a = max(0.05, min(20, aspect))
        let w = a >= 1 ? 1024 : max(16, Int(1024 * a)), h = a >= 1 ? max(16, Int(1024 / a)) : 1024
        var tex: MTLTexture?
        if let ctx = context(w, h) {
            let bg: CGFloat = cut.invert ? 1 : 0
            ctx.setFillColor(CGColor(red: bg, green: bg, blue: bg, alpha: 1))
            ctx.fill(CGRect(x: 0, y: 0, width: w, height: h))
            let fg: CGFloat = cut.invert ? 0 : 1
            ctx.setFillColor(CGColor(red: fg, green: fg, blue: fg, alpha: 1))
            func P(_ x: Double, _ y: Double) -> CGPoint { CGPoint(x: x * Double(w), y: (1 - y) * Double(h)) }
            for pts in cut.paths {
                let path = CGMutablePath()
                path.move(to: P(pts[0].x, pts[0].y))
                for i in pts.indices {
                    let a = pts[i], b = pts[(i + 1) % pts.count]
                    path.addCurve(to: P(b.x, b.y), control1: P(a.ox ?? a.x, a.oy ?? a.y), control2: P(b.ix ?? b.x, b.iy ?? b.y))
                }
                path.closeSubpath()
                ctx.addPath(path); ctx.fillPath()
            }
            tex = texture(from: ctx, w, h)
        }
        if cutMasks.count > 32 { cutMasks.removeAll() }
        cutMasks[id] = (key, tex)
        return tex
    }
}

/// Draws the Screen's layers into one MTKView.
final class StageRenderer: NSObject, MTKViewDelegate {
    var layers: () -> [FollowerModel.LayerView] = { [] }
    var blend: () -> ShowFile.Blend = { ShowFile.Blend() }
    private var viewAspect = 16.0 / 9.0
    private struct Key: Equatable { var look: DisplaySettings; var view: Double; var video: Double }
    private var buffers: [String: (key: Key, buf: MTLBuffer)] = [:]
    /// Frames drawn in the last full second (the load check shown on the info panel).
    private(set) var drawRate = 0.0
    private var drawCount = 0
    private var drawSince = CACurrentMediaTime()

    init?(view: MTKView) {
        guard let gpu = StageGPU.shared else { return nil }
        super.init()
        view.device = gpu.device
        view.colorPixelFormat = .bgra8Unorm
        view.clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 1)
        view.delegate = self
        view.preferredFramesPerSecond = 60
        view.isOpaque = true
        let s = view.drawableSize
        if s.height > 0 { viewAspect = Double(s.width / s.height) }
    }

    func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {
        if size.height > 0 { viewAspect = Double(size.width / size.height) }
    }

    func draw(in view: MTKView) {
        guard let gpu = StageGPU.shared, let rpd = view.currentRenderPassDescriptor, let drawable = view.currentDrawable,
              let cb = gpu.queue.makeCommandBuffer(), let enc = cb.makeRenderCommandEncoder(descriptor: rpd) else { return }
        let now = CACurrentMediaTime()
        drawCount += 1
        if now - drawSince >= 1 { drawRate = Double(drawCount) / (now - drawSince); drawCount = 0; drawSince = now }
        let ls = layers().filter { $0.opacity > 0 }
        let eb = blend()
        var keep: [CVMetalTexture] = []
        enc.setRenderPipelineState(gpu.pipeline)
        for l in ls {
            guard let tap = l.node?.tap else { continue }
            tap.fetch(gpu, hostNow: now)
            let video = tap.aspect
            let cut = l.cut
            let shape = (cut != nil && video > 0) ? video * cut!.w / cut!.h : video
            let key = Key(look: l.look, view: viewAspect, video: shape)
            var vb = buffers[l.id].flatMap { $0.key == key ? $0.buf : nil }
            if vb == nil, let b = gpu.vertices(l.look, viewAspect: viewAspect, videoAspect: shape) { buffers[l.id] = (key, b); vb = b }
            guard let vb else { continue }
            if let t = tap.y { keep.append(t) }
            if let t = tap.c { keep.append(t) }
            let ytex = tap.y.flatMap { CVMetalTextureGetTexture($0) }
            let ctex = tap.c.flatMap { CVMetalTextureGetTexture($0) }
            let cutTex = cut.flatMap { gpu.cutMask(l.id, $0, aspect: shape) }
            let maskTex = l.maskURL.flatMap { gpu.mask($0) }
            let s = l.look
            var u = [Float](repeating: 0, count: 24)
            u[0] = Float(s.cropL); u[1] = Float(s.cropR); u[2] = Float(s.cropT); u[3] = Float(s.cropB)
            u[4] = Float(eb.l); u[5] = Float(eb.r); u[6] = Float(eb.t); u[7] = Float(eb.b)
            u[8] = Float(eb.gamma); u[9] = 0; u[10] = ytex == nil ? 0 : 1; u[11] = Float(l.opacity)
            u[12] = ctex == nil ? 0 : tap.matrix
            u[13] = maskTex == nil ? 0 : (l.maskInvert ? 2 : 1)
            u[14] = Float(s.feather)
            if let c = cut { u[16] = Float(c.x); u[17] = Float(c.y); u[18] = Float(c.w); u[19] = Float(c.h) }
            else { u[18] = 1; u[19] = 1 }
            u[20] = cutTex == nil ? 0 : 1
            enc.setVertexBuffer(vb, offset: 0, index: 0)
            enc.setFragmentBytes(&u, length: u.count * 4, index: 0)
            enc.setFragmentTexture(ytex ?? gpu.blank, index: 0)
            enc.setFragmentTexture(ctex ?? gpu.blank, index: 1)
            enc.setFragmentTexture(maskTex ?? gpu.blank, index: 2)
            enc.setFragmentTexture(cutTex ?? gpu.blank, index: 3)
            enc.drawIndexedPrimitives(type: .triangle, indexCount: gpu.indexCount, indexType: .uint32,
                                      indexBuffer: gpu.indexBuffer, indexBufferOffset: 0)
        }
        enc.endEncoding()
        if buffers.count > ls.count + 4 { let ids = Set(ls.map(\.id)); buffers = buffers.filter { ids.contains($0.key) } }
        cb.addCompletedHandler { _ in _ = keep }
        cb.present(drawable)
        cb.commit()
    }
}

struct StageView: UIViewRepresentable {
    @ObservedObject var model: FollowerModel
    func makeCoordinator() -> Coordinator { Coordinator() }
    final class Coordinator { var renderer: StageRenderer? }
    func makeUIView(context: Context) -> MTKView {
        let v = MTKView()
        let r = StageRenderer(view: v)
        r?.layers = { [weak model] in model?.layers ?? [] }
        r?.blend = { [weak model] in model?.blend ?? ShowFile.Blend() }
        context.coordinator.renderer = r
        model.stageRenderer = r
        return v
    }
    func updateUIView(_ v: MTKView, context: Context) {}
}
