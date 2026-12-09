import Foundation
import AVFoundation
import QuartzCore
import CoreVideo

/// One playback machine. The master runs this too (with clock offset 0).
/// It follows a Schedule: start at a precise host time on the host clock, then watch the
/// media position and re-schedule the start if it drifts more than a few ms.
///
/// Two players take turns so the loop point has no gap: about a second before the end,
/// the idle player is scheduled to start at 0 exactly at the loop's host time, and the
/// renderer switches to its frames at that moment.
final class SyncNode {
    let players: [AVPlayer]
    let items: [AVPlayerItem]
    /// Frames for the Metal renderer (one per player).
    /// Added once the movie's format is known (the frame layout follows it), empty until then.
    private(set) var outputs: [AVPlayerItemVideoOutput] = []
    let url: URL
    private(set) var active = 0
    var player: AVPlayer { players[active] }
    var item: AVPlayerItem { items[active] }

    private(set) var duration: Double = 0
    /// Set for a HAP movie: its frames are read from the file and chosen straight from the schedule
    /// (AVFoundation does not play it), so the players below stay idle.
    private(set) var hap: HapFrames?
    /// Length of one frame (s), 0 until known.
    private(set) var frameDuration: Double = 0
    private(set) var videoSize = CGSize.zero
    var schedule: Schedule?
    /// master clock - local clock, nil while unknown.
    var clockOffset: () -> Double? = { 0 }

    // Tuning
    let lead = 0.12            // seconds ahead when (re)starting
    /// Re-schedule when the smoothed error passes this (s). Writing AVPlayer.rate makes it
    /// hiccup ~10 ms each time, so the rate is never changed; a re-scheduled start lands within ~0.3 ms.
    let softLimit = 0.004
    let hardLimit = 0.040      // re-schedule at once on a single error this large
    let armAhead = 1.0         // schedule the idle player this long before the loop point

    private var activeEpoch = -1
    private var needsResync = true
    /// After a scheduled start, do not judge the error until the start has really happened.
    private var settleUntil: Double = 0
    /// Host time (local) at which the idle player has been scheduled to start, if any.
    private var armedAt: Double?
    private(set) var errorEMA: Double = 0
    private(set) var resyncCount = 0
    private(set) var loopCount = 0
    /// Loop starts that used the early-read player (warm) and ones that had to seek at the loop point (cold).
    private(set) var warmStarts = 0
    private(set) var coldStarts = 0
    /// Start jumps and loops again from 0 (the Clear button over the detailed status).
    func resetCounts() { resyncCount = 0; loopCount = 0; warmStarts = 0; coldStarts = 0 }
    private(set) var lastError: Double = 0
    private var endObservers: [NSObjectProtocol] = []
    /// Muted players get their audio tracks disabled, not just isMuted: a muted AVPlayer still runs
    /// an AudioQueue and starts/stops it at every loop. With many clips ending together, those
    /// stops and the main thread reading currentTime deadlocked inside MediaToolbox (Pro, 2026-11-25).
    private(set) var muted: Bool
    private var audioApplied = false
    /// A node that only plays one channel of a sound on a second output device (Audio's L / R outputs): its picture
    /// tracks are switched off so the movie is not decoded twice.
    var audioOnly = false
    /// Item timebases, taken once when ready (reading item.timebase each tick is avoidable).
    private var timebases: [CMTimebase?] = []
    /// A player to pause a little after a loop handover (local host time), so the audible clip's
    /// audio stop does not land in the same moment as the new player's start.
    private var pendingPause: (index: Int, at: Double)?
    /// The idle player already waits at 0 with its first frames read (prepareIdle), so the loop
    /// point only starts it (Akira 2026-11-26: "ループの変わり目をキャッシュするのは？").
    private var idleReady = [false, false]
    /// Bumped whenever a player is moved, so a late seek / preroll answer is ignored.
    private var idleGen = [0, 0]
    /// Delay before preparing, spread over clips so they don't all read at the same moment.
    /// A fixed hash of the path (FNV-1a), the same on every launch and Mac (check 71 L4).
    private lazy var prepareSpread: Double = {
        var h: UInt64 = 0xcbf29ce484222325
        for b in url.path.utf8 { h = (h ^ UInt64(b)) &* 0x100000001b3 }
        return Double(h % 1000) / 1000 * 0.4
    }()

    init(url: URL, muted: Bool) {
        self.url = url
        self.muted = muted
        var ps: [AVPlayer] = [], its: [AVPlayerItem] = []
        for _ in 0..<2 {
            let it = AVPlayerItem(url: url)
            let p = AVPlayer(playerItem: it)
            p.automaticallyWaitsToMinimizeStalling = false
            // Not .pause: a player stopping by itself at its end stops its audio in the same moment
            // the other player starts at the loop point. tick() pauses it 0.3 s after the handover.
            p.actionAtItemEnd = .none
            p.isMuted = muted
            // Run playback on the host clock (the same clock the schedule uses), not the audio
            // device clock. Otherwise every player slowly drifts from the schedule (~1 ms / 90 s on Air).
            p.sourceClock = CMClockGetHostTimeClock()
            ps.append(p); its.append(it)
        }
        players = ps; items = its

        Task { @MainActor in
            if HapMovie.isHap(url: url), let m = HapMovie(url: url), let g = HapFrames(movie: m) {
                self.frameDuration = m.frameDuration
                self.videoSize = CGSize(width: m.width, height: m.height)
                self.hap = g
                self.duration = m.duration
                return
            }
            var subtype: FourCharCode? = nil
            if let track = try? await its[0].asset.loadTracks(withMediaType: .video).first {
                let fps = (try? await track.load(.nominalFrameRate)) ?? 0
                if fps > 0 { self.frameDuration = 1 / Double(fps) }
                if let sz = try? await track.load(.naturalSize) { self.videoSize = sz }
                if let f = (try? await track.load(.formatDescriptions))?.first { subtype = CMFormatDescriptionGetMediaSubType(f) }
            }
            // One layout at a time (given several, macOS may pick a slow one); the next is tried
            // only when no frame arrives (useNextFormat).
            self.formatChain = FrameFormat.chain(forCodec: subtype)
            self.makeOutputs()
            // Ready (duration > 0) only once the outputs exist.
            self.duration = (try? await its[0].asset.load(.duration))?.seconds ?? 0
        }
        for (i, it) in its.enumerated() {
            endObservers.append(NotificationCenter.default.addObserver(
                forName: .AVPlayerItemDidPlayToEndTime, object: it, queue: .main) { [weak self] _ in
                guard let self else { return }
                // If the other player is armed, the swap handles the loop. Otherwise restart on schedule.
                if i == self.active && self.armedAt == nil { self.needsResync = true }
            })
        }
    }

    private var formatChain: [OSType] = []
    private var formatIndex = 0
    /// Host time the current outputs were made.
    private(set) var outputsSince = 0.0

    private func makeOutputs() {
        guard formatChain.indices.contains(formatIndex) else { return }
        for (it, o) in zip(items, outputs) { it.remove(o) }
        let fmt = formatChain[formatIndex]
        outputs = items.map { it in
            let out = AVPlayerItemVideoOutput(pixelBufferAttributes: [
                kCVPixelBufferPixelFormatTypeKey as String: fmt,
                kCVPixelBufferMetalCompatibilityKey as String: true])
            it.add(out)
            return out
        }
        outputsSince = hostNow()
        // An output added later gets frames once the position moves: show the current one now
        // (only while stopped; a playing player brings new frames by itself).
        for p in players where p.rate == 0 {
            p.seek(to: p.currentTime(), toleranceBefore: .zero, toleranceAfter: .zero) { _ in }
        }
    }

    /// The layout the current outputs ask for.
    var currentFormat: OSType? { formatChain.indices.contains(formatIndex) ? formatChain[formatIndex] : nil }

    /// No frame arrived in this layout: try the next one. False when none is left.
    @discardableResult func useNextFormat() -> Bool {
        guard formatIndex + 1 < formatChain.count else { return false }
        formatIndex += 1
        makeOutputs()
        return true
    }

    /// The file could not be opened (a HAP movie never counts: AVFoundation not playing it is expected).
    var failed: Bool { hap == nil && items.contains { $0.status == .failed } }

    var ready: Bool { if hap != nil { return duration > 0 }; return items.allSatisfy { $0.status == .readyToPlay } && duration > 0 }

    /// Length of one loop. With a common loop (schedule.cycle, set by the master) every clip on
    /// every Mac restarts together; a shorter clip holds its last frame until then.
    /// Without it each clip loops by its own length.
    var period: Double {
        if let c = schedule?.cycle, c > 0 { return c }
        return duration
    }

    private func phase(_ t: Double) -> Double { SyncNode.wrap(t, period: period) }

    /// A time wrapped into one loop of `p` seconds (never negative; `p` <= 0 leaves it as it is).
    /// A pure function, so docs/design/sync-vectors.json can test it (docs/core/core-spec.md 3.3).
    static func wrap(_ t: Double, period p: Double) -> Double {
        guard p > 0 else { return t }
        let r = t.truncatingRemainder(dividingBy: p)
        return r < 0 ? r + p : r
    }

    /// Position in the current loop at a local host time (may be past the clip's end: holding).
    func loopPosition(atLocal h: Double) -> Double? {
        guard let s = schedule, let off = clockOffset() else { return nil }
        if !s.playing { return phase(s.anchorMedia) }
        // Before the scheduled start the media waits at the anchor.
        return phase(s.anchorMedia + max(0, h + off - s.anchorHost))
    }

    /// Where the media should be at a local host time.
    func expectedMedia(atLocal h: Double) -> Double? {
        loopPosition(atLocal: h).map { min($0, duration) }
    }

    /// At (or within the last frames before) the clip's end: the last frame is shown until the next loop.
    private func holding(_ pos: Double) -> Bool { pos >= duration - 0.05 }

    private var endTime: CMTime { CMTime(seconds: max(0, duration - 0.001), preferredTimescale: 600_000) }

    /// Which player's frames to show at a local host time. The armed player takes over exactly
    /// at the loop point, not at the next 20 Hz tick (the old one is frozen on its last frame).
    func displayIndex(atLocal h: Double) -> Int {
        if let at = armedAt, h >= at { return 1 - active }
        return active
    }

    /// Schedule the idle player to start at 0 at the loop point (local host time).
    private func arm(loopAt at: Double) {
        if pendingPause?.index == 1 - active { pendingPause = nil }
        let i = 1 - active
        // Already at 0 with its first frames read: start where it is, without seeking again. Only the
        // flag is used: any move of the player bumps idleGen and clears it, and currentTime() on the
        // main thread is what froze playback on 11/25 (check 71 M1).
        let warm = idleReady[i]
        let from: CMTime = warm ? .invalid : .zero
        if warm { warmStarts += 1 } else { coldStarts += 1 }
        idleReady[i] = false; idleGen[i] += 1
        players[i].setRate(1.0, time: from,
                           atHostTime: CMTime(seconds: at, preferredTimescale: 1_000_000_000))
        armedAt = at
    }

    /// Seek the idle player back to 0 and read its first frames now, well before the next loop point.
    private func prepareIdle(_ i: Int) {
        idleReady[i] = false; idleGen[i] += 1
        let gen = idleGen[i], p = players[i]
        DispatchQueue.main.asyncAfter(deadline: .now() + prepareSpread) { [weak self] in
            guard let self, self.idleGen[i] == gen, i != self.active, self.armedAt == nil, p.rate == 0 else { return }
            p.seek(to: .zero, toleranceBefore: .zero, toleranceAfter: .zero) { [weak self] done in
                guard done else { return }
                DispatchQueue.main.async {
                    guard let self, self.idleGen[i] == gen, p.rate == 0, p.status == .readyToPlay else { return }
                    p.preroll(atRate: 1.0) { ok in
                        DispatchQueue.main.async { [weak self] in
                            guard let self, self.idleGen[i] == gen else { return }
                            self.idleReady[i] = ok
                        }
                    }
                }
            }
        }
    }

    private func disarm() {
        if armedAt != nil { players[1 - active].pause() }
        armedAt = nil
        idleReady = [false, false]; idleGen[0] += 1; idleGen[1] += 1
    }

    func stop() {
        disarm()
        players.forEach { $0.pause() }
        endObservers.forEach { NotificationCenter.default.removeObserver($0) }
        endObservers = []
    }

    /// Volume (0...1) and output device (CoreAudio unique ID; nil = system default) of this clip's sound.
    /// `volumeR` is the right channel's own volume (nil = the same as the left): the players' volume is the louder
    /// of the two and a small tap on each item scales the quieter channel (Akira 2026-12-09).
    func setOutput(volume: Double, volumeR: Double? = nil, deviceUID: String?) {
        let l = min(1, max(0, volume)), r = min(1, max(0, volumeR ?? volume))
        let top = max(l, r)
        let g = ChannelGain.split(left: l, right: r)
        channelGain.left = g.left; channelGain.right = g.right
        wantChannelGain = wantChannelGain || abs(l - r) > 0.0005
        for p in players {
            p.volume = Float(top)
            if p.audioOutputDeviceUniqueID != deviceUID { p.audioOutputDeviceUniqueID = deviceUID }
        }
        if wantChannelGain { installChannelGain() }
    }

    /// Left / right factors read by the audio taps (one box for both players of this clip).
    private let channelGain = ChannelGain.Box()
    private var wantChannelGain = false
    private var gainItems = Set<ObjectIdentifier>()

    /// Put the tap on each item whose audio track is known; the rest wait for the next call (applyAudio runs it again).
    private func installChannelGain() {
        for it in items where !gainItems.contains(ObjectIdentifier(it)) {
            guard it.status == .readyToPlay,
                  let track = it.tracks.first(where: { $0.assetTrack?.mediaType == .audio })?.assetTrack else { continue }
            guard let mix = ChannelGain.mix(for: track, box: channelGain) else { continue }
            it.audioMix = mix
            gainItems.insert(ObjectIdentifier(it))
        }
    }

    func setMuted(_ m: Bool) {
        muted = m
        players.forEach { $0.isMuted = m }
        applyAudio()
    }

    /// Enable the audio tracks only on the clip that plays sound. Item tracks exist once the item
    /// is ready, so tick() calls this once then.
    private func applyAudio() {
        guard items.allSatisfy({ $0.status == .readyToPlay }) else { return }
        // Tracks can still be empty right after ready: try again on the next tick then.
        guard items.allSatisfy({ !$0.tracks.isEmpty }) else { return }
        audioApplied = true
        if audioOnly {
            for it in items { for t in it.tracks where t.assetTrack?.mediaType == .video && t.isEnabled { t.isEnabled = false } }
        }
        if wantChannelGain { installChannelGain() }
        for it in items {
            for t in it.tracks where t.assetTrack?.mediaType == .audio && t.isEnabled == muted {
                t.isEnabled = !muted
            }
        }
    }

    /// Media time of the active player (s).
    var position: Double {
        if hap != nil { return expectedMedia(atLocal: hostNow()) ?? 0 }
        return mediaTime(active)
    }

    /// Media time of a player read from its item's timebase. AVPlayer.currentTime() takes the
    /// player's internal lock, which audio stops at the clip's end also hold; the timebase does not.
    private func mediaTime(_ i: Int) -> Double {
        if timebases.count != items.count || timebases[i] == nil { timebases = items.map(\.timebase) }
        if let tb = timebases[i] { return CMTimebaseGetTime(tb).seconds }
        return players[i].currentTime().seconds
    }

    func tick() {
        guard ready, let s = schedule, clockOffset() != nil else { return }
        if hap != nil { lastError = 0; return }   // the frame follows the schedule directly
        if !audioApplied { applyAudio() }
        // The delayed stop after a loop handover runs whatever the state (stopped, resync...).
        if let pp = pendingPause, hostNow() >= pp.at {
            pendingPause = nil
            if pp.index != active && players[pp.index].rate != 0 { players[pp.index].pause() }
            if pp.index != active { prepareIdle(pp.index) }
        }
        if s.epoch != activeEpoch { activeEpoch = s.epoch; needsResync = true }

        if !s.playing {
            disarm()
            if player.rate != 0 { player.pause() }
            if needsResync {
                needsResync = false
                let pos = loopPosition(atLocal: hostNow()) ?? 0
                player.seek(to: holding(pos) ? endTime : CMTime(seconds: pos, preferredTimescale: 600),
                            toleranceBefore: .zero, toleranceAfter: .zero)
            }
            return
        }

        if needsResync { resync(); return }
        let now = hostNow()

        // Loop: hand over to the armed player once its start time has passed.
        if let at = armedAt, now >= at + 0.005 {
            let old = active
            active = 1 - active
            // Do not stop the old player in the same moment the new one starts (with sound, both
            // touch the audio queue together). A clip that reached its end has stopped by itself.
            pendingPause = (old, now + 0.3)
            armedAt = nil
            loopCount += 1
            settleUntil = now + 0.1
            errorEMA = 0
            return
        }

        if now < settleUntil { return }          // the scheduled start is still ahead
        guard let pos = loopPosition(atLocal: now) else { return }

        // Arm the idle player to start at 0 exactly at the next loop point.
        let remaining = period - pos
        if armedAt == nil && remaining < armAhead && remaining > 0.03 { arm(loopAt: now + remaining) }

        // Holding the last frame until the loop point: nothing to correct.
        if holding(pos) { lastError = 0; return }
        if player.rate == 0 {
            if armedAt == nil { resync() } else { lastError = 0 }   // held on the last frame, next one armed
            return
        }

        // Compare with where the media should be at the moment it was read (reading takes time;
        // comparing with the tick's start would bias the error positive).
        let t0 = hostNow()
        let actual = mediaTime(active)
        let t1 = hostNow()
        guard let want = loopPosition(atLocal: (t0 + t1) / 2), !holding(want) else { return }
        var err = actual - want
        if duration > 0 {   // shortest way around the loop point
            if err > duration / 2 { err -= duration }
            if err < -duration / 2 { err += duration }
        }
        lastError = err
        errorEMA = errorEMA * 0.8 + err * 0.2

        if armedAt == nil && (abs(err) > hardLimit || abs(errorEMA) > softLimit) {
            resync()
        }
    }

    /// Start (or restart) exactly on schedule: at local host time now+lead, at the media time
    /// the schedule says for that moment.
    func resync() {
        disarm()
        prepareIdle(1 - active)   // read the next loop's first frames early here too
        var startLocal = hostNow() + lead
        // If the schedule starts later than that (play / jump announce ~0.3 s ahead),
        // start exactly at the scheduled moment instead of playing early.
        if let s = schedule, let off = clockOffset() { startLocal = max(startLocal, s.anchorHost - off) }
        guard let pos = loopPosition(atLocal: startLocal) else { return }
        needsResync = false
        errorEMA = 0
        if holding(pos) {
            // Show the last frame until the loop point. Not counted as a jump: a shorter clip
            // does this every loop. Arm the other player now if the loop point is close
            // (tick() would be too late), otherwise tick() arms it.
            player.pause()
            player.seek(to: endTime, toleranceBefore: .zero, toleranceAfter: .zero)
            let at = startLocal + (period - pos), ahead = at - hostNow()
            if ahead > 0.03 && ahead < armAhead + lead { arm(loopAt: at) }
            settleUntil = hostNow()
            return
        }
        resyncCount += 1
        settleUntil = startLocal + 0.1
        // Near the end: tick() waits until settleUntil, which may be past the loop point, so arm now.
        let at = startLocal + (period - pos), ahead = at - hostNow()
        if ahead > 0.03 && ahead < armAhead + lead + 0.1 { arm(loopAt: at) }
        player.setRate(1.0,
                       time: CMTime(seconds: pos, preferredTimescale: 600_000),
                       atHostTime: CMTime(seconds: startLocal, preferredTimescale: 1_000_000_000))
    }
}
