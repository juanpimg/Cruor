// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "CruorWebViewKit",
    platforms: [.iOS(.v15)],
    products: [
        .library(name: "CruorWebViewKit", targets: ["CruorWebViewKit"]),
    ],
    targets: [
        .binaryTarget(
            name: "CruorWebViewXCFramework",
            path: "CruorWebView.xcframework"
        ),
        .target(
            name: "CruorWebViewKit",
            dependencies: ["CruorWebViewXCFramework"],
            path: "."
        ),
    ]
)
