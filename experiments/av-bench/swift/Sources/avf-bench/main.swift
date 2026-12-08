// Baseline: how fast and how steadily does AVFoundation (AVAssetReader + VideoToolbox) deliver decoded frames?
// ベースライン: AVFoundation（AVAssetReader + VideoToolbox）がどれだけ速く・均等にコマを渡せるか。
// usage: avf-bench <file> [--loops N]   prints one JSON line.
import AVFoundation
import Foundation

func now() -> Double { Double(DispatchTime.now().uptimeNanoseconds) / 1e6 } // ms

struct Run { var ttff: Double; var frames: Int; var gaps: [Double]; var total: Double }

func decodeOnce(_ url: URL) throws -> Run {
    let t0 = now()
    let asset = AVURLAsset(url: url)
    guard let track = asset.tracks(withMediaType: .video).first else { throw NSError(domain: "avf", code: 1) }
    let reader = try AVAssetReader(asset: asset)
    let out = AVAssetReaderTrackOutput(track: track, outputSettings: [
        kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange])
    out.alwaysCopiesSampleData = false
    reader.add(out)
    reader.startReading()
    var ttff = -1.0, n = 0, last = t0
    var gaps: [Double] = []
    while let s = out.copyNextSampleBuffer() {
        _ = s
        let t = now()
        if n == 0 { ttff = t - t0 } else { gaps.append(t - last) }
        last = t; n += 1
    }
    return Run(ttff: ttff, frames: n, gaps: gaps, total: now() - t0)
}

func pct(_ a: [Double], _ p: Double) -> Double {
    if a.isEmpty { return 0 }
    let s = a.sorted(); return s[min(s.count - 1, Int(Double(s.count) * p))]
}

let args = CommandLine.arguments
guard args.count >= 2 else { print("usage: avf-bench <file> [--loops N]"); exit(2) }
let url = URL(fileURLWithPath: args[1])
var loops = 3
if let i = args.firstIndex(of: "--loops"), i + 1 < args.count { loops = Int(args[i + 1]) ?? 3 }
do {
    var runs: [Run] = []
    for _ in 0..<loops { runs.append(try decodeOnce(url)) }
    let all = runs.flatMap { $0.gaps }
    let frames = runs.map { $0.frames }.reduce(0, +)
    let total = runs.map { $0.total }.reduce(0, +)
    // ttff of run 0 = cold start; later runs = loop restart (seam) cost
    let o: [String: Any] = [
        "engine": "avfoundation", "file": url.lastPathComponent, "loops": loops,
        "cold_ttff_ms": runs[0].ttff, "seam_ttff_ms": runs.count > 1 ? runs[1...].map { $0.ttff }.max() ?? 0 : 0,
        "frames_per_loop": runs[0].frames,
        "decode_fps": Double(frames) / (total / 1000),
        "gap_p50_ms": pct(all, 0.5), "gap_p99_ms": pct(all, 0.99), "gap_max_ms": all.max() ?? 0,
    ]
    let d = try JSONSerialization.data(withJSONObject: o, options: [.sortedKeys])
    print(String(data: d, encoding: .utf8)!)
} catch { print("{\"engine\":\"avfoundation\",\"error\":\"\(error)\"}"); exit(1) }
