import ApplicationServices
import AppKit
import Carbon
import CoreGraphics
import Foundation

enum InputMenuError: Error, CustomStringConvertible {
    case blocked(String)
    case failed(String)

    var description: String {
        switch self {
        case let .blocked(message), let .failed(message): message
        }
    }
}

let inputMenuIdentifiers = Set([
    "com.apple.menuextra.inputmenu",
    "com.apple.menuextra.textinput",
    "com.apple.inputmethod.menu"
])
let inputMenuTitles = Set(["Input Menu", "Input menu", "Text Input", "入力メニュー"])
let hiraganaTitles = Set(["Hiragana", "ひらがな", "Japanese"])
let maximumDepth = 8
let maximumNodes = 1_000
let pollTimeout: TimeInterval = 30

struct AXRecord {
    let element: AXUIElement
    let ownerBundle: String
    let role: String?
    let title: String?
    let identifier: String?
    let description: String?
    let depth: Int

    var json: [String: Any] {
        ["owner_bundle": ownerBundle, "role": role ?? (NSNull() as Any), "title": title ?? (NSNull() as Any),
         "identifier": identifier ?? (NSNull() as Any),
         "description": description ?? (NSNull() as Any), "depth": depth]
    }
}

final class AXCollector {
    var records: [AXRecord] = []
    let ownerBundle: String

    init(ownerBundle: String) { self.ownerBundle = ownerBundle }

    func collect(_ element: AXUIElement, depth: Int) {
        guard depth <= maximumDepth, records.count < maximumNodes,
              !records.contains(where: { CFEqual($0.element, element) }) else { return }
        let record = AXRecord(element: element, ownerBundle: ownerBundle,
                              role: stringAttribute(element, kAXRoleAttribute),
                              title: stringAttribute(element, kAXTitleAttribute),
                              identifier: stringAttribute(element, kAXIdentifierAttribute),
                              description: stringAttribute(element, kAXDescriptionAttribute),
                              depth: depth)
        records.append(record)
        guard depth < maximumDepth, records.count < maximumNodes else { return }
        var children: CFTypeRef?
        guard AXUIElementCopyAttributeValue(element, kAXChildrenAttribute as CFString, &children) == .success,
              let childArray = children as? [AXUIElement] else { return }
        for child in childArray {
            collect(child, depth: depth + 1)
            if records.count >= maximumNodes { return }
        }
    }
}

func stringAttribute(_ element: AXUIElement, _ attribute: String) -> String? {
    var value: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, attribute as CFString, &value) == .success else { return nil }
    return value as? String
}

func writeJSON(_ value: Any, to url: URL) throws {
    let data = try JSONSerialization.data(withJSONObject: value, options: [.prettyPrinted, .sortedKeys])
    try data.write(to: url, options: .atomic)
}

func requireCI() throws {
    guard ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] == "true",
          ProcessInfo.processInfo.environment["RUNNER_OS"] == "macOS" else {
        throw InputMenuError.blocked("input menu automation requires a GitHub Actions macOS runner")
    }
    guard AXIsProcessTrusted() else {
        throw InputMenuError.blocked("Accessibility permission is unavailable")
    }
}

func requireExpectedHostFrontmost(_ pid: pid_t) throws {
    guard NSWorkspace.shared.frontmostApplication?.processIdentifier == pid else {
        throw InputMenuError.failed("expected host is not frontmost")
    }
}

func menuApplications() -> [NSRunningApplication] {
    NSWorkspace.shared.runningApplications.filter { application in
        guard let bundleID = application.bundleIdentifier else { return false }
        return bundleID == "com.apple.TextInputMenuAgent" ||
            bundleID == "com.apple.systemuiserver"
    }
}

func collectMenuRecords() throws -> (records: [AXRecord], applications: [[String: Any]]) {
    let applications = menuApplications()
    guard !applications.isEmpty else {
        throw InputMenuError.failed("TextInputMenuAgent/SystemUIServer is not running")
    }
    var records: [AXRecord] = []
    var applicationJSON: [[String: Any]] = []
    for application in applications {
        let root = AXUIElementCreateApplication(application.processIdentifier)
        AXUIElementSetMessagingTimeout(root, 2)
        let collector = AXCollector(ownerBundle: application.bundleIdentifier ?? "")
        collector.collect(root, depth: 0)
        for attribute in [kAXMenuBarAttribute, kAXExtrasMenuBarAttribute] {
            var menuBar: CFTypeRef?
            if AXUIElementCopyAttributeValue(root, attribute as CFString, &menuBar) == .success,
               let menuBar, CFGetTypeID(menuBar) == AXUIElementGetTypeID() {
                collector.collect(unsafeBitCast(menuBar, to: AXUIElement.self), depth: 1)
            }
        }
        records.append(contentsOf: collector.records)
        applicationJSON.append([
            "pid": application.processIdentifier,
            "bundle_identifier": application.bundleIdentifier ?? "",
            "localized_name": application.localizedName ?? "",
            "records": collector.records.map(\.json)
        ])
    }
    return (records, applicationJSON)
}

func saveSnapshot(_ applications: [[String: Any]], stage: String, directory: URL) throws {
    try writeJSON(["stage": stage, "applications": applications,
                   "maximum_depth": maximumDepth, "maximum_nodes": maximumNodes],
                  to: directory.appendingPathComponent("input-menu-ax-\(stage).json"))
}

func currentInputSourceName() throws -> String {
    guard let source = TISCopyCurrentKeyboardInputSource()?.takeRetainedValue(),
          let value = TISGetInputSourceProperty(source, kTISPropertyLocalizedName) else {
        throw InputMenuError.failed("current input source name is unavailable")
    }
    let name = Unmanaged<CFString>.fromOpaque(value).takeUnretainedValue() as String
    guard !name.isEmpty else { throw InputMenuError.failed("current input source name is empty") }
    return name
}

func inputMenuCandidates(_ records: [AXRecord], currentSourceName: String) -> [AXRecord] {
    records.filter { record in
        guard record.role == kAXMenuBarItemRole else { return false }
        // Native13の実AX記録では、入力status itemだけが無題で現在の方式名をdescriptionに持つ。
        let currentSourceItem = record.ownerBundle == "com.apple.TextInputMenuAgent" &&
            record.title == nil && record.description == currentSourceName
        return currentSourceItem ||
            (record.identifier.map(inputMenuIdentifiers.contains) ?? false) ||
            (record.title.map(inputMenuTitles.contains) ?? false) ||
            (record.description.map(inputMenuTitles.contains) ?? false)
    }
}

func hiraganaCandidates(_ records: [AXRecord]) -> [AXRecord] {
    records.filter { record in
        record.role == kAXMenuItemRole && record.title.map(hiraganaTitles.contains) == true
    }
}
