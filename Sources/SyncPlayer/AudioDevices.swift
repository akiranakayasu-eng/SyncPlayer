import Foundation
import CoreAudio

/// The sound output devices of this Mac (for the seat's "Output" menu). A device is named by its
/// CoreAudio unique ID, which is what `AVPlayer.audioOutputDeviceUniqueID` takes.
enum AudioDevices {
    struct Device: Identifiable, Equatable {
        var id: String      // unique ID
        var name: String
    }

    private static func string(_ obj: AudioObjectID, _ selector: AudioObjectPropertySelector) -> String? {
        var addr = AudioObjectPropertyAddress(mSelector: selector, mScope: kAudioObjectPropertyScopeGlobal,
                                              mElement: kAudioObjectPropertyElementMain)
        var cf: Unmanaged<CFString>?
        var size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
        guard AudioObjectGetPropertyData(obj, &addr, 0, nil, &size, &cf) == noErr, let v = cf else { return nil }
        return v.takeRetainedValue() as String
    }

    private static func hasOutput(_ obj: AudioObjectID) -> Bool {
        var addr = AudioObjectPropertyAddress(mSelector: kAudioDevicePropertyStreams, mScope: kAudioObjectPropertyScopeOutput,
                                              mElement: kAudioObjectPropertyElementMain)
        var size: UInt32 = 0
        return AudioObjectGetPropertyDataSize(obj, &addr, 0, nil, &size) == noErr && size > 0
    }

    /// Every device that has an output (speakers, HDMI, Bluetooth, USB, ...), as the Mac lists them now.
    static func outputs() -> [Device] {
        var addr = AudioObjectPropertyAddress(mSelector: kAudioHardwarePropertyDevices, mScope: kAudioObjectPropertyScopeGlobal,
                                              mElement: kAudioObjectPropertyElementMain)
        var size: UInt32 = 0
        guard AudioObjectGetPropertyDataSize(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size) == noErr else { return [] }
        var ids = [AudioObjectID](repeating: 0, count: Int(size) / MemoryLayout<AudioObjectID>.size)
        guard AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &addr, 0, nil, &size, &ids) == noErr else { return [] }
        return ids.compactMap { id in
            guard hasOutput(id), let uid = string(id, kAudioDevicePropertyDeviceUID) else { return nil }
            return Device(id: uid, name: string(id, kAudioObjectPropertyName) ?? uid)
        }
    }

    /// The device to use for a saved UID: itself when this Mac has it now, else nil (the default
    /// output). A show from another Mac names devices this one may not have.
    static func resolve(_ uid: String?) -> String? {
        guard let uid, !uid.isEmpty else { return nil }
        return outputs().contains { $0.id == uid } ? uid : nil
    }
}
