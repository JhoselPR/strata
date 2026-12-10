import Foundation

/// Resolves where the app keeps its data.
public enum DataDirectory {
    /// Uses `STRATA_DATA_DIR` when set, otherwise `<home>/Library/Application Support/Strata`.
    /// Creates the folder if missing.
    public static func resolve(env: [String: String], home: URL) -> URL {
        let url: URL
        if let path = env["STRATA_DATA_DIR"], !path.isEmpty {
            url = URL(fileURLWithPath: path)
        } else {
            url = home.appendingPathComponent("Library/Application Support/Strata")
        }
        try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url
    }
}
