import Foundation
import Darwin

/// Opt-in launch measurement: with `STRATA_LAUNCH_TIMING=1` the app writes
/// `launch-ready <ms>` to stderr once, counted from the process start time
/// (kernel `p_starttime`), so it includes dyld and runtime startup.
public enum LaunchTiming {
    nonisolated(unsafe) private static var reported = false

    /// Milliseconds since this process started, or nil if the kernel does not say.
    public static func millisecondsSinceProcessStart() -> Int? {
        var info = kinfo_proc()
        var size = MemoryLayout<kinfo_proc>.stride
        var mib: [Int32] = [CTL_KERN, KERN_PROC, KERN_PROC_PID, getpid()]
        guard sysctl(&mib, UInt32(mib.count), &info, &size, nil, 0) == 0 else { return nil }
        let start = info.kp_proc.p_un.__p_starttime
        let startSeconds = Double(start.tv_sec) + Double(start.tv_usec) / 1_000_000
        return Int(((Date().timeIntervalSince1970 - startSeconds) * 1000).rounded())
    }

    /// Writes the measurement once when enabled by the environment.
    @MainActor
    public static func reportReadyOnce(env: [String: String] = ProcessInfo.processInfo.environment) {
        guard env["STRATA_LAUNCH_TIMING"] == "1", !reported,
              let ms = millisecondsSinceProcessStart() else { return }
        reported = true
        FileHandle.standardError.write(Data("launch-ready \(ms)\n".utf8))
    }
}
