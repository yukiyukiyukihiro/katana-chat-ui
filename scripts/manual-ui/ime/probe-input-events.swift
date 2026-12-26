extension Probe {
    func waitForOwnWindow() throws -> (AXUIElement, [AXUIElement], CGPoint, CGSize) {
        guard let child else { throw ProbeError.failed("host process was not launched") }
        let deadline = Date().addingTimeInterval(30)
        var requestedX: CGFloat?
        while Date() < deadline {
            guard child.isRunning else { throw ProbeError.failed("host exited before its window appeared") }
            guard let app = NSRunningApplication(processIdentifier: child.processIdentifier) else {
                RunLoop.current.run(until: Date().addingTimeInterval(0.1))
                continue
            }
            _ = app.activate(options: [])
            if NSWorkspace.shared.frontmostApplication?.processIdentifier == child.processIdentifier {
                let application = AXUIElementCreateApplication(child.processIdentifier)
                var windows: CFTypeRef?
                if AXUIElementCopyAttributeValue(application, kAXWindowsAttribute as CFString, &windows) == .success,
                   let windowArray = windows as? [AXUIElement], !windowArray.isEmpty {
                    var position: CFTypeRef?
                    var size: CFTypeRef?
                    if AXUIElementCopyAttributeValue(windowArray[0], kAXPositionAttribute as CFString, &position) == .success,
                       AXUIElementCopyAttributeValue(windowArray[0], kAXSizeAttribute as CFString, &size) == .success,
                       let position, let size {
                        let positionValue = position as! AXValue
                        let sizeValue = size as! AXValue
                        var origin = CGPoint.zero
                        var extent = CGSize.zero
                        if AXValueGetValue(positionValue, .cgPoint, &origin),
                           AXValueGetValue(sizeValue, .cgSize, &extent), extent.width > 0, extent.height > 120 {
                            guard let screen = NSScreen.main?.frame,
                                  [origin.x, origin.y, extent.width, extent.height, screen.minX, screen.maxX].allSatisfy(\.isFinite),
                                  extent.width <= screen.width else {
                                throw ProbeError.failed("host window does not fit the isolated display width")
                            }
                            let visibleX = min(max(origin.x, screen.minX), screen.maxX - extent.width)
                            if abs(origin.x - visibleX) <= 0.5 {
                                return (application, windowArray, origin, extent)
                            }
                            if requestedX != visibleX {
                                // CIの小さい画面でも、所有processのwindow全幅を撮影する。
                                var destination = CGPoint(x: visibleX, y: origin.y)
                                guard let value = AXValueCreate(.cgPoint, &destination),
                                      AXUIElementSetAttributeValue(windowArray[0], kAXPositionAttribute as CFString, value) == .success else {
                                    throw ProbeError.failed("own host window could not be moved inside the isolated display")
                                }
                                result["window_horizontal_reposition"] = ["from": origin.x, "to": visibleX]
                                requestedX = visibleX
                            }
                        }
                    }
                }
            }
            RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        }
        throw ProbeError.failed("timed out waiting for own host frontmost AX window")
    }

    func waitForSelectedInputSource(expected: String) throws -> String {
        let deadline = Date().addingTimeInterval(30)
        while Date() < deadline {
            if let current = TISCopyCurrentKeyboardInputSource()?.takeRetainedValue(),
               let currentID = inputSourceID(current), currentID == expected { return currentID }
            RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        }
        throw ProbeError.blocked("selected input source did not become current")
    }

    func assertOwnHostFrontmost(requireInputSource: Bool = true) throws {
        guard let child, child.isRunning,
              NSWorkspace.shared.frontmostApplication?.processIdentifier == child.processIdentifier else {
            throw ProbeError.failed("own host is not frontmost")
        }
        guard requireInputSource else { return }
        guard let current = TISCopyCurrentKeyboardInputSource()?.takeRetainedValue(),
              inputSourceID(current) == selectedInputSourceID else {
            throw ProbeError.failed("selected input source changed before input event")
        }
    }

    func inputSourceID(_ source: TISInputSource) -> String? {
        guard let pointer = TISGetInputSourceProperty(source, kTISPropertyInputSourceID) else { return nil }
        return Unmanaged<CFString>.fromOpaque(pointer).takeUnretainedValue() as String
    }

    func clickComposer() throws {
        try assertOwnHostFrontmost(requireInputSource: false)
        guard let event = CGEvent(mouseEventSource: nil, mouseType: .leftMouseDown,
                                  mouseCursorPosition: composerPoint, mouseButton: .left) else {
            throw ProbeError.failed("cannot create composer click")
        }
        event.post(tap: .cghidEventTap)
        guard let up = CGEvent(mouseEventSource: nil, mouseType: .leftMouseUp,
                               mouseCursorPosition: composerPoint, mouseButton: .left) else {
            throw ProbeError.failed("cannot create composer click release")
        }
        up.post(tap: .cghidEventTap)
        try assertOwnHostFrontmost(requireInputSource: false)
    }

    func sendTextKeys(_ keys: [CGKeyCode]) throws { for key in keys { try sendKey(key) } }

    func sendInputSourceShortcut() throws {
        try assertOwnHostFrontmost(requireInputSource: false)
        guard let modifierDown = CGEvent(keyboardEventSource: nil, virtualKey: CGKeyCode(kVK_Control), keyDown: true),
              let modifierUp = CGEvent(keyboardEventSource: nil, virtualKey: CGKeyCode(kVK_Control), keyDown: false) else {
            throw ProbeError.failed("cannot create input-source shortcut modifier")
        }
        modifierDown.type = .flagsChanged
        modifierDown.flags = .maskControl
        modifierUp.type = .flagsChanged
        modifierUp.flags = []
        modifierDown.post(tap: .cghidEventTap)
        defer { modifierUp.post(tap: .cghidEventTap) }
        try sendKey(49, flags: .maskControl, requireInputSource: false)
        result["input_source_shortcut"] = "Control down, Space down/up, Control up"
    }

    func sendKey(_ key: CGKeyCode, flags: CGEventFlags = [], requireInputSource: Bool = true) throws {
        try assertOwnHostFrontmost(requireInputSource: requireInputSource)
        guard let down = CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: true) else {
            throw ProbeError.failed("cannot create key event \(key)")
        }
        down.flags = flags
        let pressedAt = ProcessInfo.processInfo.systemUptime
        down.timestamp = CGEventTimestamp(pressedAt * 1_000_000_000)
        down.post(tap: .cghidEventTap)
        // キーの押下時間をdown/up間で再現し、瞬時のtapとの差を同一runnerで比較する。
        if args.keyHoldMilliseconds > 0 {
            Thread.sleep(forTimeInterval: Double(args.keyHoldMilliseconds) / 1000)
        }
        guard let up = CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: false) else {
            throw ProbeError.failed("cannot create key release \(key)")
        }
        up.flags = flags
        // 子はpost呼出し中にも処理を終え得るため、ACKの下限は呼出し直前とする。
        let releasedAt = ProcessInfo.processInfo.systemUptime
        up.timestamp = CGEventTimestamp(releasedAt * 1_000_000_000)
        up.post(tap: .cghidEventTap)
        let releasePostReturnedAt = ProcessInfo.processInfo.systemUptime
        postedKeys.append(["key_code": Int(key), "uptime": ProcessInfo.processInfo.systemUptime,
                           "modifier_flags": flags.rawValue,
                           "cg_timestamp_seconds": Double(down.timestamp) / 1_000_000_000,
                           "release_timestamp_seconds": Double(up.timestamp) / 1_000_000_000,
                           "pressed_at_uptime": pressedAt,
                           "released_at_uptime": releasedAt,
                           "release_post_returned_at_uptime": releasePostReturnedAt,
                           "actual_hold_milliseconds": (releasedAt - pressedAt) * 1000,
                           "keyboard_type": down.getIntegerValueField(.keyboardEventKeyboardType)])
        result["posted_keys"] = postedKeys
        guard (releasedAt - pressedAt) * 1000 >= Double(args.keyHoldMilliseconds) else {
            throw ProbeError.failed("native key hold ended before its requested duration")
        }
    }


}

import AppKit
import ApplicationServices
import Carbon
import CoreGraphics
import CoreFoundation
import CryptoKit
import Foundation
import ImageIO
import Vision
