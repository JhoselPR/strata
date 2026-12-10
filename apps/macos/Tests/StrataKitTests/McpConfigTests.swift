import Foundation
import Testing
@testable import StrataKit

@Test func mcp_json_and_command_escape_paths() throws {
    let binary = URL(fileURLWithPath: "/Applications/My \"App\"/Strata.app/Contents/MacOS/strata-mcp")
    let dir = URL(fileURLWithPath: "/Users/o'brien/Data \\ dir")

    let json = McpConfig.desktopJSON(binary: binary, dataDir: dir)
    let parsed = try #require(
        JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: [String: [String: Any]]]
    )
    let server = try #require(parsed["mcpServers"]?["strata"])
    #expect(server["command"] as? String == binary.path)
    #expect(server["args"] as? [String] == ["--data-dir", dir.path])
    #expect(json.contains("\n"))
    #expect(!json.contains("\\/"))
    let commandAt = try #require(json.range(of: "\"command\""))
    let argsAt = try #require(json.range(of: "\"args\""))
    #expect(commandAt.lowerBound < argsAt.lowerBound)

    let command = McpConfig.claudeCodeCommand(binary: binary, dataDir: dir)
    #expect(command == "claude mcp add strata -- '/Applications/My \"App\"/Strata.app/Contents/MacOS/strata-mcp' --data-dir '/Users/o'\\''brien/Data \\ dir'")
}

@Test func mcp_binary_url_points_into_the_bundle() {
    let bundle = URL(fileURLWithPath: "/Applications/Strata.app")
    #expect(McpConfig.binaryURL(bundleURL: bundle).path == "/Applications/Strata.app/Contents/MacOS/strata-mcp")
}
