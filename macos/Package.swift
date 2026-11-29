// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "KeyGuru",
    platforms: [.macOS(.v14)],
    products: [.executable(name: "KeyGuru", targets: ["KeyGuru"])],
    targets: [
        .executableTarget(name: "KeyGuru", resources: [.copy("Resources/KeyboardBlueprints.json")]),
        .testTarget(name: "KeyGuruTests", dependencies: ["KeyGuru"], path: "Tests", resources: [.copy("Fixtures")])
    ]
)
