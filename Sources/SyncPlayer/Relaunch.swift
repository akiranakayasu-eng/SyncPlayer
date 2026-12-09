import Foundation

/// "Reopen if it quits by itself" (exhibition Setup, per Mac, off by default).
///
/// A small LaunchAgent runs a shell check every 20 s: if SyncPlayer is not running and the app did
/// not end on purpose, it opens the app again. "On purpose" = the app wrote the marker file in
/// `willTerminate` (⌘Q, Q, SIGTERM from `kill`, restart, shut down, log out). A crash, a hang that is
/// force-quit, or a kill -9 leaves no marker, so those reopen the app within about 20 s. The marker is
/// removed at every launch. Turn the switch off to stop a force-quit from coming back.
enum Relaunch {
    static let label = "com.nakayasu.syncplayer.relaunch"
    static let defaultsKey = "relaunch.wanted"
    static let interval = 20

    static var supportDir: URL { ShowStore.standardBase }
    static var markerURL: URL { supportDir.appendingPathComponent("clean-quit") }
    static var plistURL: URL {
        FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/LaunchAgents/\(label).plist")
    }

    /// The shell check. Quotes in paths are not expected (the app and the marker live in plain places).
    static func script(appPath: String, marker: String) -> String {
        "[ -e '\(marker)' ] && exit 0; pgrep -x SyncPlayer >/dev/null && exit 0; open '\(appPath)'"
    }

    static func plist(appPath: String, marker: String) -> String {
        let s = script(appPath: appPath, marker: marker)
            .replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "<", with: "&lt;").replacingOccurrences(of: ">", with: "&gt;")
        return """
        <?xml version="1.0" encoding="UTF-8"?>
        <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
        <plist version="1.0"><dict>
        <key>Label</key><string>\(label)</string>
        <key>ProgramArguments</key><array><string>/bin/sh</string><string>-c</string><string>\(s)</string></array>
        <key>StartInterval</key><integer>\(interval)</integer>
        <key>RunAtLoad</key><false/>
        </dict></plist>

        """
    }

    /// Called at every launch: the app has not ended on purpose any more.
    static func clearMarker() { try? FileManager.default.removeItem(at: markerURL) }
    /// Called from `willTerminate`: this end was on purpose.
    static func writeMarker() {
        try? FileManager.default.createDirectory(at: supportDir, withIntermediateDirectories: true)
        try? Data().write(to: markerURL)
    }

    static var wanted: Bool { UserDefaults.standard.bool(forKey: defaultsKey) }

    /// Writes (or removes) the LaunchAgent and loads it. The file names this app, whose name carries its
    /// version, so it is written again at every launch while the switch is on.
    @discardableResult
    static func apply(_ on: Bool, appPath: String = Bundle.main.bundlePath) -> Bool {
        if ShowStore.isolated != nil { return false }   // a test or a data-folder run never touches this Mac's LaunchAgent
        let fm = FileManager.default
        let uid = getuid()
        func launchctl(_ args: [String]) {
            let p = Process(); p.launchPath = "/bin/launchctl"; p.arguments = args
            p.standardOutput = FileHandle.nullDevice; p.standardError = FileHandle.nullDevice
            try? p.run(); p.waitUntilExit()
        }
        launchctl(["bootout", "gui/\(uid)/\(label)"])
        if !on { try? fm.removeItem(at: plistURL); return true }
        do {
            try fm.createDirectory(at: plistURL.deletingLastPathComponent(), withIntermediateDirectories: true)
            try plist(appPath: appPath, marker: markerURL.path).write(to: plistURL, atomically: true, encoding: .utf8)
        } catch { return false }
        launchctl(["bootstrap", "gui/\(uid)", plistURL.path])
        return true
    }
}
