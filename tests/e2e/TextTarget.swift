// A minimal text app for end-to-end tests. It logs what is typed into each field.
// Usage: TextTarget OUTPUT.json   Commands on stdin: "focus a", "focus b", "focus secret", "back" (clicks
// the back button of the mouse over this window), "quit".
import AppKit

final class Delegate: NSObject, NSApplicationDelegate {
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 620, height: 360),
                          styleMask: [.titled, .closable], backing: .buffered, defer: false)
    var a = NSTextView(), b = NSTextField(), secret = NSSecureTextField()
    var backs = 0

    func applicationDidFinishLaunching(_ note: Notification) {
        let scroll = NSScrollView(frame: NSRect(x: 20, y: 120, width: 580, height: 220))
        a.frame = scroll.bounds
        a.font = .systemFont(ofSize: 18)
        scroll.documentView = a
        b.frame = NSRect(x: 20, y: 70, width: 580, height: 28)
        secret.frame = NSRect(x: 20, y: 25, width: 580, height: 28)
        for view in [scroll, b, secret] as [NSView] { window.contentView?.addSubview(view) }
        window.title = "Phutloei text target"
        window.center()
        window.level = .normal
        focus("a")
        NSEvent.addLocalMonitorForEvents(matching: .otherMouseDown) { self.backs += 1; return $0 }
        Timer.scheduledTimer(withTimeInterval: 0.1, repeats: true) { _ in self.write() }
        FileHandle.standardInput.readabilityHandler = { handle in
            let text = String(decoding: handle.availableData, as: UTF8.self)
            if text.isEmpty { handle.readabilityHandler = nil; return }
            for line in text.split(separator: "\n") {
                DispatchQueue.main.async {
                    if line == "back" { return self.back() }
                    line == "quit" ? NSApp.terminate(nil) : self.focus(line.replacingOccurrences(of: "focus ", with: ""))
                }
            }
        }
    }

    func focus(_ name: String) {
        NSApp.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
        window.makeFirstResponder(name == "a" ? a : name == "b" ? b : secret)
    }

    func back() {
        let height = NSScreen.screens[0].frame.height
        let point = CGPoint(x: window.frame.midX, y: height - window.frame.midY)
        for type in [CGEventType.otherMouseDown, .otherMouseUp] {
            let event = CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: point,
                                mouseButton: CGMouseButton(rawValue: 3)!)
            event?.post(tap: .cghidEventTap)
        }
    }

    func write() {
        let state: [String: Any] = ["a": a.string, "b": b.stringValue, "secret_length": secret.stringValue.count,
                                    "active": NSApp.isActive, "key": window.isKeyWindow, "backs": backs]
        let data = try? JSONSerialization.data(withJSONObject: state)
        try? data?.write(to: URL(fileURLWithPath: CommandLine.arguments[1]), options: .atomic)
    }
}

let app = NSApplication.shared
let delegate = Delegate()
app.delegate = delegate
app.setActivationPolicy(.regular)
// Command-V reaches a text field through the Edit menu.
let edit = NSMenuItem()
edit.submenu = NSMenu(title: "Edit")
edit.submenu?.addItem(withTitle: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
let bar = NSMenu()
bar.addItem(NSMenuItem())
bar.addItem(edit)
app.mainMenu = bar
app.run()
