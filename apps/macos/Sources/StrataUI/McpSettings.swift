import SwiftUI
import AppKit
import StrataKit

/// Shows how to connect Claude to the MCP server bundled in the app.
struct McpSettings: View {
    let dataDir: URL

    private var binary: URL { McpConfig.binaryURL(bundleURL: Bundle.main.bundleURL) }
    private var binaryExists: Bool { FileManager.default.fileExists(atPath: binary.path) }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(L("Connect Claude to your tasks: the MCP server uses the same data as the app."))
                .foregroundStyle(.secondary)
            if binaryExists {
                block(title: "Claude Desktop (claude_desktop_config.json)",
                      text: McpConfig.desktopJSON(binary: binary, dataDir: dataDir))
                block(title: "Claude Code (Terminal)",
                      text: McpConfig.claudeCodeCommand(binary: binary, dataDir: dataDir))
            } else {
                Text(L("Bundle the app with scripts/bundle-app.sh to get the server's path"))
                    .padding(.top, 8)
            }
            Spacer(minLength: 0)
        }
        .padding(20)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func block(title: String, text: String) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(title).font(.headline)
                Spacer()
                Button(L("Copy")) {
                    NSPasteboard.general.clearContents()
                    NSPasteboard.general.setString(text, forType: .string)
                }
            }
            Text(text)
                .font(.system(.caption, design: .monospaced))
                .textSelection(.enabled)
                .padding(8)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(.quaternary.opacity(0.5), in: RoundedRectangle(cornerRadius: 6))
        }
    }
}
