import AVFoundation
import MediaToolbox

/// Left / right volume of a movie's sound (Akira 2026-12-09: "Audio で L と R を別々に音量調整").
/// AVPlayer has one volume for both channels, so the louder channel's volume is the player's and a tap on the
/// audio track multiplies the quieter channel by the rest (0...1). Only used while the two volumes differ.
enum ChannelGain {
    /// The factors the tap applies (read on the audio thread, written on the main thread: plain floats, a torn read
    /// of one only gives one buffer with the old value).
    final class Box {
        var left: Float = 1
        var right: Float = 1
        var channels: UInt32 = 0
        var interleaved = false
        var isFloat32 = false
    }

    /// The player's volume is max(l, r); these are what each channel is multiplied by (the louder one stays 1).
    static func split(left l: Double, right r: Double) -> (left: Float, right: Float) {
        let top = max(l, r)
        guard top > 0 else { return (1, 1) }
        return (Float(l / top), Float(r / top))
    }

    /// Scale two channels of float samples (not interleaved: one buffer each; or interleaved: L R L R ...).
    static func apply(_ b: UnsafeMutableAudioBufferListPointer, frames: Int, left: Float, right: Float, interleaved: Bool) {
        if interleaved {
            guard let first = b.first, let data = first.mData?.assumingMemoryBound(to: Float.self), first.mNumberChannels >= 2 else { return }
            let n = Int(first.mNumberChannels)
            for i in 0..<frames { data[i * n] *= left; data[i * n + 1] *= right }
        } else {
            guard b.count >= 2 else { return }
            for (k, g) in [(0, left), (1, right)] {
                guard let d = b[k].mData?.assumingMemoryBound(to: Float.self) else { continue }
                let n = min(frames, Int(b[k].mDataByteSize) / MemoryLayout<Float>.size)
                for i in 0..<n { d[i] *= g }
            }
        }
    }

    /// An audio mix that runs the tap on `track`.
    static func mix(for track: AVAssetTrack, box: Box) -> AVAudioMix? {
        var callbacks = MTAudioProcessingTapCallbacks(
            version: kMTAudioProcessingTapCallbacksVersion_0,
            clientInfo: Unmanaged.passRetained(box).toOpaque(),
            init: { _, clientInfo, storageOut in storageOut.pointee = clientInfo },
            finalize: { tap in Unmanaged<Box>.fromOpaque(MTAudioProcessingTapGetStorage(tap)).release() },
            prepare: { tap, _, format in
                let b = Unmanaged<Box>.fromOpaque(MTAudioProcessingTapGetStorage(tap)).takeUnretainedValue()
                let f = format.pointee
                b.isFloat32 = f.mFormatID == kAudioFormatLinearPCM && (f.mFormatFlags & kAudioFormatFlagIsFloat) != 0 && f.mBitsPerChannel == 32
                b.interleaved = (f.mFormatFlags & kAudioFormatFlagIsNonInterleaved) == 0
                b.channels = f.mChannelsPerFrame
            },
            unprepare: nil,
            process: { tap, frames, _, list, framesOut, flagsOut in
                guard MTAudioProcessingTapGetSourceAudio(tap, frames, list, flagsOut, nil, framesOut) == noErr else { return }
                let b = Unmanaged<Box>.fromOpaque(MTAudioProcessingTapGetStorage(tap)).takeUnretainedValue()
                guard b.isFloat32, b.channels >= 2 else { return }   // mono or odd formats pass through unchanged
                ChannelGain.apply(UnsafeMutableAudioBufferListPointer(list), frames: Int(framesOut.pointee), left: b.left, right: b.right, interleaved: b.interleaved)
            })
        #if compiler(>=6.3)
        var tapRef: MTAudioProcessingTap?
        #else
        var tapRef: Unmanaged<MTAudioProcessingTap>?
        #endif
        guard MTAudioProcessingTapCreate(kCFAllocatorDefault, &callbacks, kMTAudioProcessingTapCreationFlag_PostEffects, &tapRef) == noErr,
              let created = tapRef else { return nil }
        #if compiler(>=6.3)
        let tap = created
        #else
        let tap = created.takeRetainedValue()
        #endif
        let params = AVMutableAudioMixInputParameters(track: track)
        params.audioTapProcessor = tap
        let mix = AVMutableAudioMix()
        mix.inputParameters = [params]
        return mix
    }
}
