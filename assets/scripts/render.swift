// Renders a page to PNG frames with the system web view. macOS only.
// Usage: swift render.swift URL OUT_FOLDER WIDTH HEIGHT [END_MS STEP_MS]
// With END_MS the page's seek(ms) is called before every frame; otherwise one picture is taken.
import AppKit
import WebKit

let args = CommandLine.arguments
let page = URL(string: args[1])!
let out = URL(fileURLWithPath: args[2])
let size = NSSize(width: Double(args[3])!, height: Double(args[4])!)
let times: [Int?] = args.count > 6 ? stride(from: 0, to: Int(args[5])!, by: Int(args[6])!).map { $0 } : [nil]

@MainActor func render() async throws {
    let view = WKWebView(frame: NSRect(origin: .zero, size: size))
    let window = NSWindow(contentRect: view.frame, styleMask: .borderless, backing: .buffered, defer: false)
    window.contentView = view
    if page.isFileURL {
        let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
        view.loadFileURL(page, allowingReadAccessTo: root)
    } else {
        view.load(URLRequest(url: page))
    }
    try await Task.sleep(for: .seconds(2))
    let shot = WKSnapshotConfiguration()
    shot.afterScreenUpdates = true
    for (index, time) in times.enumerated() {
        if let time { _ = try await view.evaluateJavaScript("seek(\(time)); 0") }
        let image = try await view.takeSnapshot(configuration: shot)
        let bitmap = NSBitmapImageRep(data: image.tiffRepresentation!)!
        let name = String(format: "%04d.png", index)
        try bitmap.representation(using: .png, properties: [:])!.write(to: out.appendingPathComponent(name))
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
Task { @MainActor in
    do { try await render() } catch { print("failed: \(error)"); exit(1) }
    exit(0)
}
app.run()
