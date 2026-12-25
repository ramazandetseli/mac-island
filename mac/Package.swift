// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Kavra",
    platforms: [.macOS(.v14)],
    targets: [.executableTarget(name: "Kavra", path: "Sources")]
)
