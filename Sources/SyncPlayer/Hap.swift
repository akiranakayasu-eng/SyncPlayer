import Foundation
import Metal

/// HAP playback (Hap1 = RGB DXT1, Hap5 = HAP Alpha, HapY = HAP Q). The picture stays GPU-compressed:
/// a frame is read from the movie file, unpacked (Snappy) and uploaded as it is as a BC1 / BC3
/// texture, so the CPU never converts colours and the GPU reads a quarter to a half of the memory
/// a BGRA frame needs. AVFoundation plays none of this, so the movie file is read here: the sample
/// tables of the QuickTime container give where each frame lies, and the frame to show comes
/// straight from the schedule (position -> frame number), so there is no player to drift.
/// Not supported: HAP Q Alpha (HapM, two pictures in one frame), HAP R (BC7), and the movie's sound.
final class HapMovie {
    enum Kind { case dxt1, dxt5, ycocg }
    let kind: Kind
    /// The picture's size, and the size of the texture (a multiple of 4: the encoder pads).
    let width: Int, height: Int, paddedWidth: Int, paddedHeight: Int
    let frameCount: Int
    let duration: Double
    private let times: [Double]
    private let offsets: [UInt64]
    private let sizes: [UInt32]
    private let data: Data

    /// Size in bytes of one frame's picture after unpacking.
    var pictureBytes: Int { (paddedWidth / 4) * (paddedHeight / 4) * blockBytes }
    var blockBytes: Int { kind == .dxt1 ? 8 : 16 }
    var pixelFormat: MTLPixelFormat { kind == .dxt1 ? .bc1_rgba : .bc3_rgba }
    var frameDuration: Double { frameCount > 0 ? duration / Double(frameCount) : 0 }

    /// First frame whose start is at or before `t` (seconds); the last frame past the end.
    func frameIndex(at t: Double) -> Int {
        guard frameCount > 0 else { return 0 }
        var lo = 0, hi = frameCount - 1
        while lo < hi {
            let mid = (lo + hi + 1) / 2
            if times[mid] <= t { lo = mid } else { hi = mid - 1 }
        }
        return lo
    }

    func time(ofFrame i: Int) -> Double { times.indices.contains(i) ? times[i] : 0 }

    // MARK: container

    private struct Atom { let type: String; let end: Int; let body: Int }

    private static func u16(_ d: Data, _ i: Int) -> Int {
        let a = Int(d[d.startIndex + i]), b = Int(d[d.startIndex + i + 1])
        return (a << 8) | b
    }
    private static func u32(_ d: Data, _ i: Int) -> Int {
        let a = Int(d[d.startIndex + i]), b = Int(d[d.startIndex + i + 1])
        let c = Int(d[d.startIndex + i + 2]), e = Int(d[d.startIndex + i + 3])
        return (a << 24) | (b << 16) | (c << 8) | e
    }
    private static func u64(_ d: Data, _ i: Int) -> Int { (u32(d, i) << 32) | u32(d, i + 4) }
    private static func code(_ d: Data, _ i: Int) -> String {
        String(bytes: d[(d.startIndex + i)..<(d.startIndex + i + 4)], encoding: .isoLatin1) ?? ""
    }

    private static func atoms(_ d: Data, _ from: Int, _ to: Int) -> [Atom] {
        var out: [Atom] = []
        var p = from
        while p + 8 <= to {
            var size = u32(d, p)
            let type = code(d, p + 4)
            var body = p + 8
            if size == 1 {
                guard p + 16 <= to else { break }
                size = u64(d, p + 8); body = p + 16
            } else if size == 0 {
                size = to - p
            }
            guard size >= body - p, p + size <= to else { break }
            out.append(Atom(type: type, end: p + size, body: body))
            p += size
        }
        return out
    }

    private static func child(_ d: Data, _ a: Atom, _ type: String) -> Atom? {
        atoms(d, a.body, a.end).first { $0.type == type }
    }

    private struct Parsed {
        var kind: Kind, width: Int, height: Int, frames: Int, duration: Double
        var times: [Double], offsets: [UInt64], sizes: [UInt32]
    }

    /// True when the file's first HAP video track is of a kind this player shows (cheap: reads the
    /// atoms down to the sample description only).
    static func isHap(url: URL) -> Bool {
        guard let d = try? Data(contentsOf: url, options: .alwaysMapped) else { return false }
        return parse(d, probeOnly: true) != nil
    }

    init?(url: URL) {
        guard let d = try? Data(contentsOf: url, options: .alwaysMapped), let m = HapMovie.parse(d, probeOnly: false) else { return nil }
        kind = m.kind; width = m.width; height = m.height
        paddedWidth = (m.width + 3) / 4 * 4; paddedHeight = (m.height + 3) / 4 * 4
        frameCount = m.frames; duration = m.duration
        times = m.times; offsets = m.offsets; sizes = m.sizes; data = d
    }

    private static func parse(_ d: Data, probeOnly: Bool) -> Parsed? {
        let top = atoms(d, 0, d.count)
        guard let moov = top.first(where: { $0.type == "moov" }) else { return nil }
        for trak in atoms(d, moov.body, moov.end) where trak.type == "trak" {
            guard let mdia = child(d, trak, "mdia"), let minf = child(d, mdia, "minf"),
                  let stbl = child(d, minf, "stbl"), let stsd = child(d, stbl, "stsd"),
                  let mdhd = child(d, mdia, "mdhd") else { continue }
            let e = stsd.body + 8   // version/flags, entry count, then the first entry
            guard e + 36 <= stsd.end else { continue }
            let k: Kind
            switch code(d, e + 4) {
            case "Hap1": k = .dxt1
            case "Hap5": k = .dxt5
            case "HapY": k = .ycocg
            default: continue
            }
            let w = u16(d, e + 32), h = u16(d, e + 34)
            guard w > 0, h > 0 else { continue }
            if probeOnly { return Parsed(kind: k, width: w, height: h, frames: 0, duration: 0, times: [], offsets: [], sizes: []) }
            guard mdhd.body + 24 <= mdhd.end else { continue }
            let ver = Int(d[d.startIndex + mdhd.body])
            let ts = Double(u32(d, mdhd.body + (ver == 1 ? 20 : 12)))
            guard ts > 0 else { continue }

            // Frame sizes.
            guard let stsz = child(d, stbl, "stsz"), stsz.body + 12 <= stsz.end else { continue }
            let fixed = u32(d, stsz.body + 4), n = u32(d, stsz.body + 8)
            guard n > 0, stsz.body + 12 + (fixed == 0 ? 4 * n : 0) <= stsz.end else { continue }
            var sz = [UInt32](repeating: UInt32(fixed), count: n)
            if fixed == 0 { for i in 0..<n { sz[i] = UInt32(u32(d, stsz.body + 12 + 4 * i)) } }

            // Frame start times (decode time; HAP has no reordering).
            guard let stts = child(d, stbl, "stts"), stts.body + 8 <= stts.end else { continue }
            let nt = u32(d, stts.body + 4)
            guard stts.body + 8 + 8 * nt <= stts.end else { continue }
            var tm: [Double] = []
            tm.reserveCapacity(n)
            var tick = 0
            for i in 0..<nt {
                let cnt = u32(d, stts.body + 8 + 8 * i), delta = u32(d, stts.body + 12 + 8 * i)
                var c = 0
                while c < cnt && tm.count < n { tm.append(Double(tick) / ts); tick += delta; c += 1 }
                if tm.count >= n { break }
            }
            guard tm.count == n else { continue }
            let total = Double(tick) / ts

            // Where each frame lies: chunk offsets and how many samples each chunk holds.
            guard let stsc = child(d, stbl, "stsc"), stsc.body + 8 <= stsc.end else { continue }
            let nc = u32(d, stsc.body + 4)
            guard nc > 0, stsc.body + 8 + 12 * nc <= stsc.end else { continue }
            var runs: [(first: Int, per: Int)] = []
            for i in 0..<nc { runs.append((u32(d, stsc.body + 8 + 12 * i), u32(d, stsc.body + 12 + 12 * i))) }
            var chunkOffsets: [UInt64] = []
            if let co = child(d, stbl, "stco"), co.body + 8 <= co.end {
                let cnt = u32(d, co.body + 4)
                guard co.body + 8 + 4 * cnt <= co.end else { continue }
                for i in 0..<cnt { chunkOffsets.append(UInt64(u32(d, co.body + 8 + 4 * i))) }
            } else if let co = child(d, stbl, "co64"), co.body + 8 <= co.end {
                let cnt = u32(d, co.body + 4)
                guard co.body + 8 + 8 * cnt <= co.end else { continue }
                for i in 0..<cnt { chunkOffsets.append(UInt64(u64(d, co.body + 8 + 8 * i))) }
            } else { continue }
            var off: [UInt64] = []
            off.reserveCapacity(n)
            var run = 0
            for (ci, base) in chunkOffsets.enumerated() {
                while run + 1 < runs.count && runs[run + 1].first <= ci + 1 { run += 1 }
                var o = base
                var c = 0
                while c < runs[run].per && off.count < n {
                    let idx = off.count
                    off.append(o); o += UInt64(sz[idx]); c += 1
                }
            }
            guard off.count == n else { continue }
            // Every frame must lie inside the file.
            var inside = true
            for i in 0..<n where off[i] + UInt64(sz[i]) > UInt64(d.count) { inside = false; break }
            guard inside else { continue }
            return Parsed(kind: k, width: w, height: h, frames: n, duration: total, times: tm, offsets: off, sizes: sz)
        }
        return nil
    }

    // MARK: frames

    /// Unpack frame `i` into `dst` (`pictureBytes` long). False when the frame is not valid HAP of this movie's kind.
    func decode(frame i: Int, into dst: UnsafeMutablePointer<UInt8>) -> Bool {
        guard i >= 0, i < frameCount else { return false }
        let start = Int(offsets[i]), n = Int(sizes[i]), cap = pictureBytes
        return data.withUnsafeBytes { raw -> Bool in
            guard let base = raw.baseAddress?.assumingMemoryBound(to: UInt8.self), start + n <= raw.count else { return false }
            return HapDecode.frame(base + start, n, kind: kind, into: dst, capacity: cap)
        }
    }
}

/// The byte-level parts of HAP, apart from the container so they can be checked alone.
enum HapDecode {
    /// A section header: 3-byte length and a type byte (or 0 and a 4-byte length after the type).
    static func section(_ p: UnsafePointer<UInt8>, _ n: Int) -> (length: Int, type: UInt8, header: Int)? {
        guard n >= 4 else { return nil }
        var len = Int(p[0]) | (Int(p[1]) << 8) | (Int(p[2]) << 16)
        var header = 4
        if len == 0 {
            guard n >= 8 else { return nil }
            len = Int(p[4]) | (Int(p[5]) << 8) | (Int(p[6]) << 16) | (Int(p[7]) << 24)
            header = 8
        }
        guard header + len <= n else { return nil }
        return (len, p[3], header)
    }

    /// One whole HAP frame. The texture-format nibble must match the movie (0xB DXT1, 0xE DXT5, 0xF scaled YCoCg DXT5).
    static func frame(_ p: UnsafePointer<UInt8>, _ n: Int, kind: HapMovie.Kind,
                      into dst: UnsafeMutablePointer<UInt8>, capacity cap: Int) -> Bool {
        guard let s = section(p, n) else { return false }
        let want: UInt8 = kind == .dxt1 ? 0x0B : (kind == .dxt5 ? 0x0E : 0x0F)
        guard s.type & 0x0F == want else { return false }
        let body = p + s.header
        switch s.type >> 4 {
        case 0x0A:                                   // not packed
            guard s.length == cap else { return false }
            memcpy(dst, body, cap)
            return true
        case 0x0B:                                   // Snappy
            return snappy(body, s.length, into: dst, capacity: cap) == cap
        case 0x0C:                                   // several chunks, each packed on its own
            return chunks(body, s.length, into: dst, capacity: cap)
        default:
            return false
        }
    }

    private static func chunks(_ p: UnsafePointer<UInt8>, _ n: Int, into dst: UnsafeMutablePointer<UInt8>, capacity cap: Int) -> Bool {
        guard let ins = section(p, n), ins.type == 0x01 else { return false }
        var comps: [UInt8] = [], sizes: [Int] = [], offs: [Int] = []
        var q = ins.header
        let insEnd = ins.header + ins.length
        while q < insEnd {
            guard let t = section(p + q, insEnd - q) else { return false }
            let b = p + q + t.header
            switch t.type {
            case 0x02: comps = (0..<t.length).map { b[$0] }
            case 0x03, 0x04:
                guard t.length % 4 == 0 else { return false }
                var v: [Int] = []
                for k in 0..<(t.length / 4) {
                    let b0 = Int(b[4 * k]), b1 = Int(b[4 * k + 1]), b2 = Int(b[4 * k + 2]), b3 = Int(b[4 * k + 3])
                    v.append(b0 | (b1 << 8) | (b2 << 16) | (b3 << 24))
                }
                if t.type == 0x03 { sizes = v } else { offs = v }
            default: break
            }
            q += t.header + t.length
        }
        guard !comps.isEmpty, comps.count == sizes.count, offs.isEmpty || offs.count == comps.count else { return false }
        var src = insEnd, out = 0
        for k in 0..<comps.count {
            guard sizes[k] >= 0, src + sizes[k] <= n else { return false }
            let at = offs.isEmpty ? out : offs[k]
            guard at >= 0, at <= cap else { return false }
            let room = cap - at
            switch comps[k] {
            case 0x0A:
                guard sizes[k] <= room else { return false }
                memcpy(dst + at, p + src, sizes[k])
                out = at + sizes[k]
            case 0x0B:
                guard let w = snappy(p + src, sizes[k], into: dst + at, capacity: room) else { return false }
                out = at + w
            default: return false
            }
            src += sizes[k]
        }
        return out == cap
    }

    /// Snappy (raw, not framed). Returns the bytes written, nil when the data is damaged or does not fit.
    static func snappy(_ src: UnsafePointer<UInt8>, _ n: Int, into dst: UnsafeMutablePointer<UInt8>, capacity cap: Int) -> Int? {
        var ip = 0, ulen = 0, shift = 0
        while true {
            guard ip < n, shift <= 28 else { return nil }
            let b = Int(src[ip]); ip += 1
            ulen |= (b & 0x7f) << shift
            if b < 0x80 { break }
            shift += 7
        }
        guard ulen <= cap else { return nil }
        var op = 0
        while ip < n {
            let tag = Int(src[ip]); ip += 1
            if tag & 3 == 0 {
                var len = tag >> 2
                if len >= 60 {
                    let extra = len - 59
                    guard ip + extra <= n else { return nil }
                    len = 0
                    for k in 0..<extra { len |= Int(src[ip + k]) << (8 * k) }
                    ip += extra
                }
                len += 1
                guard ip + len <= n, op + len <= ulen else { return nil }
                memcpy(dst + op, src + ip, len)
                ip += len; op += len
            } else {
                var len = 0, offset = 0
                switch tag & 3 {
                case 1:
                    len = ((tag >> 2) & 7) + 4
                    guard ip < n else { return nil }
                    offset = ((tag >> 5) << 8) | Int(src[ip]); ip += 1
                case 2:
                    len = (tag >> 2) + 1
                    guard ip + 2 <= n else { return nil }
                    offset = Int(src[ip]) | (Int(src[ip + 1]) << 8); ip += 2
                default:
                    len = (tag >> 2) + 1
                    guard ip + 4 <= n else { return nil }
                    offset = Int(src[ip]) | (Int(src[ip + 1]) << 8) | (Int(src[ip + 2]) << 16) | (Int(src[ip + 3]) << 24)
                    ip += 4
                }
                guard offset > 0, offset <= op, op + len <= ulen else { return nil }
                if offset >= len {
                    memcpy(dst + op, dst + op - offset, len)
                } else {
                    for k in 0..<len { dst[op + k] = dst[op + k - offset] }   // the copy overlaps itself
                }
                op += len
            }
        }
        return op == ulen ? op : nil
    }
}

/// The decoded frames of one HAP movie: a small ring of textures filled on a background queue, a few
/// frames ahead of the one being shown. The picture on the screen never waits: when a frame is not
/// ready yet, the last one shown stays.
final class HapFrames {
    let movie: HapMovie
    private let ring: [MTLTexture]
    private var slotFrame: [Int]
    private var pending = Set<Int>()
    private var lastShown: MTLTexture?
    private let lock = NSLock()
    private let queue = DispatchQueue(label: "syncplayer.hap", qos: .userInteractive)
    private let scratch: UnsafeMutablePointer<UInt8>
    /// Frames decoded (all time) and frames that could not be unpacked, for the status.
    private(set) var decoded = 0
    private(set) var failed = 0
    static let slots = 8, ahead = 3

    init?(movie: HapMovie) {
        guard let gpu = GPU.shared, gpu.device.supportsBCTextureCompression else { return nil }
        let td = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: movie.pixelFormat,
                                                          width: movie.paddedWidth, height: movie.paddedHeight, mipmapped: false)
        td.usage = .shaderRead
        td.storageMode = gpu.device.hasUnifiedMemory ? .shared : .managed
        var t: [MTLTexture] = []
        for _ in 0..<HapFrames.slots {
            guard let x = gpu.device.makeTexture(descriptor: td) else { return nil }
            t.append(x)
        }
        self.movie = movie
        ring = t
        slotFrame = Array(repeating: -1, count: HapFrames.slots)
        scratch = UnsafeMutablePointer<UInt8>.allocate(capacity: movie.pictureBytes)
    }

    deinit { scratch.deallocate() }

    /// The texture of frame `i` if it is ready (else the last one shown), and asks for the next few.
    func texture(frame i: Int) -> MTLTexture? {
        lock.lock(); defer { lock.unlock() }
        for k in 0..<HapFrames.ahead { request((i + k) % max(1, movie.frameCount)) }
        let s = i % HapFrames.slots
        if slotFrame[s] == i { lastShown = ring[s]; return ring[s] }
        return lastShown
    }

    /// Caller holds the lock.
    private func request(_ f: Int) {
        let s = f % HapFrames.slots
        guard slotFrame[s] != f, !pending.contains(f), pending.count < HapFrames.slots - 2 else { return }
        pending.insert(f)
        queue.async { [weak self] in self?.decode(f) }
    }

    private func decode(_ f: Int) {
        let s = f % HapFrames.slots
        let ok = movie.decode(frame: f, into: scratch)
        lock.lock()
        if ok { slotFrame[s] = -1 }   // the slot is being rewritten: nobody takes it for the old frame
        lock.unlock()
        if ok {
            let bpr = (movie.paddedWidth / 4) * movie.blockBytes
            ring[s].replace(region: MTLRegionMake2D(0, 0, movie.paddedWidth, movie.paddedHeight),
                            mipmapLevel: 0, withBytes: scratch, bytesPerRow: bpr)
        }
        lock.lock()
        if ok { slotFrame[s] = f; decoded += 1 } else { failed += 1 }
        pending.remove(f)
        lock.unlock()
    }
}
