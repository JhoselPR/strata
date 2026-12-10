import Foundation

/// Text blocks that connect an AI client to the MCP server bundled in the app.
public enum McpConfig {
    /// Where the server lives inside the app bundle.
    public static func binaryURL(bundleURL: URL) -> URL {
        bundleURL.appendingPathComponent("Contents/MacOS/strata-mcp")
    }

    /// Claude Desktop entry for `claude_desktop_config.json`, pretty-printed, `command` before `args`.
    public static func desktopJSON(binary: URL, dataDir: URL) -> String {
        // Built by hand so the key order is stable; each value is escaped by JSONEncoder.
        func quoted(_ s: String) -> String {
            let encoder = JSONEncoder()
            encoder.outputFormatting = [.withoutEscapingSlashes]
            guard let data = try? encoder.encode(s), let text = String(data: data, encoding: .utf8) else {
                return "\"\""
            }
            return text
        }
        return """
        {
          "mcpServers" : {
            "strata" : {
              "command" : \(quoted(binary.path)),
              "args" : [
                "--data-dir",
                \(quoted(dataDir.path))
              ]
            }
          }
        }
        """
    }

    /// Shell command that registers the server in Claude Code.
    public static func claudeCodeCommand(binary: URL, dataDir: URL) -> String {
        "claude mcp add strata -- \(shellQuoted(binary.path)) --data-dir \(shellQuoted(dataDir.path))"
    }

    private static func shellQuoted(_ s: String) -> String {
        "'" + s.replacingOccurrences(of: "'", with: "'\\''") + "'"
    }
}
