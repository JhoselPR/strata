// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "Strata",
    platforms: [.macOS(.v15)],
    products: [
        .executable(name: "Strata", targets: ["Strata"]),
    ],
    targets: [
        .binaryTarget(name: "StrataFFI", path: "Frameworks/StrataFFI.xcframework"),
        .target(
            name: "StrataBindings",
            dependencies: ["StrataFFI"],
            swiftSettings: [.swiftLanguageMode(.v5)]
        ),
        .target(name: "StrataKit", dependencies: ["StrataBindings"]),
        .target(name: "StrataUI", dependencies: ["StrataKit"]),
        .executableTarget(name: "Strata", dependencies: ["StrataUI"]),
        .testTarget(name: "StrataKitTests", dependencies: ["StrataKit"]),
        .testTarget(name: "StrataUITests", dependencies: ["StrataUI"]),
    ]
)
