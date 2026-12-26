import AppKit
import Foundation

enum ReferenceError: Error, CustomStringConvertible {
    case blocked(String)
    case failed(String)

    var description: String {
        switch self {
        case let .blocked(message), let .failed(message): message
        }
    }
}

final class ReferenceApplicationDelegate: NSObject, NSApplicationDelegate {
    private let trace: TraceWriter
    private var window: NSWindow?

    init(trace: TraceWriter) { self.trace = trace }

    func applicationDidFinishLaunching(_ notification: Notification) {
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1280, height: 900),
                              styleMask: [.titled, .closable, .miniaturizable, .resizable],
                              backing: .buffered, defer: false)
        window.title = "katana-chat-ui harness appkit"
        window.center()
        let view = ReferenceTextView(frame: NSRect(x: 360, y: 80, width: 560, height: 88), trace: trace)
        view.autoresizingMask = [.minXMargin, .maxXMargin]
        window.contentView = NSView(frame: NSRect(origin: .zero, size: window.contentLayoutRect.size))
        window.contentView?.addSubview(view)
        self.window = window
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        window.makeFirstResponder(view)
        view.startNativeStateObservation()
        trace.write(["kind": "reference-ready", "title": window.title,
                     "window": ["width": window.frame.width, "height": window.frame.height],
                     "textView": ["x": view.frame.minX, "y": view.frame.minY,
                                  "width": view.frame.width, "height": view.frame.height],
                     "firstResponder": window.firstResponder === view])
    }

    func applicationWillTerminate(_ notification: Notification) {
        window?.contentView?.subviews.compactMap { $0 as? ReferenceTextView }.forEach { $0.stopNativeStateObservation() }
        trace.close()
    }
}

@main
struct MacOSAppKitReferenceMain {
    static func main() {
        do {
            guard ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] == "true",
                  ProcessInfo.processInfo.environment["RUNNER_OS"] == "macOS" else {
                throw ReferenceError.blocked("must run only on a GitHub Actions macOS runner")
            }
            if let requestedSource = ProcessInfo.processInfo.environment["KCU_REFERENCE_CONTEXT_SOURCE"],
               requestedSource != ReferenceTextView.diagnosticSourceID {
                throw ReferenceError.failed("unsupported KCU_REFERENCE_CONTEXT_SOURCE")
            }
            guard let path = ProcessInfo.processInfo.environment["KCU_TRACE_PATH"] else {
                throw ReferenceError.failed("KCU_TRACE_PATH is required")
            }
            let trace = try TraceWriter(path: path)
            let app = NSApplication.shared
            app.setActivationPolicy(.regular)
            let delegate = ReferenceApplicationDelegate(trace: trace)
            app.delegate = delegate
            withExtendedLifetime(delegate) { app.run() }
        } catch let error as ReferenceError {
            fputs("macOS AppKit reference \(error)\n", stderr)
            if case .blocked = error { exit(77) }
            exit(1)
        } catch {
            fputs("macOS AppKit reference \(error)\n", stderr)
            exit(1)
        }
    }
}
