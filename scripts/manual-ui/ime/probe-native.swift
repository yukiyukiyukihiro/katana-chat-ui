extension Probe {
    func permissionPreflight() throws {
        try runnerPreflight()
    }

    func configureNativeObserver(_ process: Process) throws {
        guard let path = ProcessInfo.processInfo.environment["KCU_NATIVE_IME_OBSERVER_DYLIB"] else {
            guard confirmationMode != "observed" else {
                throw ProbeError.blocked("observed confirmation requires the native observer library")
            }
            return
        }
        guard path.hasPrefix("/"), FileManager.default.isReadableFile(atPath: path) else {
            throw ProbeError.usage("native observer library must be a readable absolute path")
        }
        let events = args.artifacts.appendingPathComponent("\(args.host)-native-ime.jsonl")
        let request = args.artifacts.appendingPathComponent("native-ime-prepare.request")
        nativeTrace = events
        nativePrepareRequest = request
        process.environment?["DYLD_INSERT_LIBRARIES"] = path
        process.environment?["KCU_NATIVE_IME_EXPECTED_BINARY"] = args.binary.lastPathComponent
        process.environment?["KCU_NATIVE_IME_TRACE_PATH"] = events.path
        process.environment?["KCU_NATIVE_IME_PREPARE_PATH"] = request.path
        for key in ["GITHUB_ACTIONS", "RUNNER_OS"] {
            process.environment?[key] = ProcessInfo.processInfo.environment[key]
        }
        result["native_observer"] = ["library": path, "library_sha256": sha256(URL(fileURLWithPath: path)),
                                     "trace": events.path, "prepare_request": request.path]
    }

    func nativeRecords() throws -> [[String: Any]] {
        guard let nativeTrace, FileManager.default.fileExists(atPath: nativeTrace.path) else { return [] }
        return try NativeKeyAcknowledgement.parseCompleteRecords(Data(contentsOf: nativeTrace))
    }

    func exactNativeBool(_ value: Any?) -> Bool? {
        guard let number = value as? NSNumber, CFGetTypeID(number) == CFBooleanGetTypeID() else { return nil }
        return number.boolValue
    }

    func rectValue(_ value: Any?) -> CGRect? {
        guard let dict = value as? [String: Any],
              let x = dict["x"] as? NSNumber, let y = dict["y"] as? NSNumber,
              let width = dict["width"] as? NSNumber, let height = dict["height"] as? NSNumber else { return nil }
        let rect = CGRect(x: x.doubleValue, y: y.doubleValue, width: width.doubleValue, height: height.doubleValue)
        return rect.isNull || rect.isInfinite || rect.width <= 0 || rect.height <= 0 ? nil : rect
    }

    func prepareNativeInputContext() throws {
        guard let request = nativePrepareRequest else { return }
        try Data().write(to: request, options: .withoutOverwriting)
        let deadline = Date().addingTimeInterval(30)
        while Date() < deadline {
            let records = try nativeRecords()
            if let error = records.last(where: { $0["kind"] as? String == "mode-error" }) {
                result["native_mode_error"] = error
                throw ProbeError.blocked("native client input-context preparation failed")
            }
            if let ready = records.last(where: { $0["kind"] as? String == "mode-ready" }) {
                guard ready["selected_input_source"] as? String == "com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese",
                      exactNativeBool(ready["selected_matches"]) == true,
                      exactNativeBool(ready["current_client_matches"]) == true,
                      exactNativeBool(ready["client_matches_window"]) == true,
                      exactNativeBool(ready["app_active"]) == true,
                      exactNativeBool(ready["window_key"]) == true,
                      exactNativeBool(ready["window_visible"]) == true,
                      exactNativeBool(ready["actual_has_marked"]) == false,
                      let contentRect = rectValue(ready["window_content_rect"]) else {
                    throw ProbeError.failed("native client did not acknowledge a fresh Japanese input context")
                }
                nativeContentRect = contentRect
                result["native_mode_ready"] = ready
                try assertOwnHostFrontmost()
                return
            }
            guard child?.isRunning == true else { throw ProbeError.failed("host exited before native input-context readiness") }
            RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        }
        throw ProbeError.blocked("native input-context readiness was not acknowledged")
    }

    func waitForNativeKey(keyCode: UInt16, phase: String) throws -> NativeKeyAcknowledgement? {
        guard let nativeTrace else { return nil }
        guard let posted = postedKeys.last, posted["key_code"] as? Int == Int(keyCode),
              let pressed = posted["pressed_at_uptime"] as? Double,
              let released = posted["released_at_uptime"] as? Double else {
            throw ProbeError.failed("native key acknowledgement has no matching posted key")
        }
        let deadline = Date().addingTimeInterval(30)
        while Date() < deadline {
            let data = try Data(contentsOf: nativeTrace)
            if let acknowledgement = try NativeKeyAcknowledgement.parseAndSelect(
                data, expectedKeyCode: keyCode, pressedAtUptime: pressed, releasedAtUptime: released
            ) {
                result["native_ack_\(phase)"] = ["key_code": Int(acknowledgement.keyCode),
                                                 "event_timestamp": acknowledgement.eventTimestamp,
                                                 "handler_end_uptime": acknowledgement.handlerEndUptime,
                                                 "native_has_marked": acknowledgement.nativeHasMarked]
                return acknowledgement
            }
            guard child?.isRunning == true else { throw ProbeError.failed("host exited before native key acknowledgement") }
            RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        }
        throw ProbeError.failed("native keyUp processing was not acknowledged for phase \(phase)")
    }

    func nativeTextEvents() throws -> [NativeTextEvent] {
        guard let nativeTrace, FileManager.default.fileExists(atPath: nativeTrace.path) else {
            throw ProbeError.blocked("native text callback trace is unavailable")
        }
        return try NativeTextEvent.parseJSONL(Data(contentsOf: nativeTrace))
    }

    func nativeTextBarrier() throws -> NativeTextBarrier {
        let events = try nativeTextEvents()
        return NativeTextBarrier(eventCount: events.count, capturedAtUptime: ProcessInfo.processInfo.systemUptime)
    }

    func waitForNativeText(barrier: NativeTextBarrier, kind: NativeTextEvent.Kind,
                                   expectedTexts: [String], marked: Bool, phase: String) throws -> NativeTextEvent {
        let deadline = Date().addingTimeInterval(30)
        while Date() < deadline {
            let events = try nativeTextEvents()
            if let event = try NativeTextEvent.selectFresh(events, baselineEventCount: barrier.eventCount,
                                                          baselineUptime: barrier.capturedAtUptime, kind: kind,
                                                          expectedTexts: Set(expectedTexts), expectedMarked: marked) {
                result["native_text_\(phase)"] = ["kind": event.kind.rawValue, "text": event.text,
                                                    "uptime": event.uptime, "native_has_marked": event.nativeHasMarked]
                return event
            }
            guard child?.isRunning == true else { throw ProbeError.failed("host exited before native text callback \(phase)") }
            RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        }
        throw ProbeError.failed("native text callback was not observed for phase \(phase)")
    }

    func waitForLatestNativeText(barrier: NativeTextBarrier, kind: NativeTextEvent.Kind,
                                         marked: Bool) throws -> NativeTextEvent {
        let deadline = Date().addingTimeInterval(30)
        while Date() < deadline {
            let events = try nativeTextEvents()
            if let event = NativeTextEvent.latestFresh(events, baselineEventCount: barrier.eventCount,
                                                       baselineUptime: barrier.capturedAtUptime, kind: kind,
                                                       expectedMarked: marked), !event.text.isEmpty {
                return event
            }
            guard child?.isRunning == true else { throw ProbeError.failed("host exited before candidate callback") }
            RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        }
        throw ProbeError.failed("fresh candidate callback was not observed")
    }

    func waitForNativeTextAnyState(barrier: NativeTextBarrier, kind: NativeTextEvent.Kind,
                                           expectedTexts: [String], phase: String) throws -> NativeTextEvent {
        let deadline = Date().addingTimeInterval(30)
        while Date() < deadline {
            let events = try nativeTextEvents()
            if let event = NativeTextEvent.latestFresh(events, baselineEventCount: barrier.eventCount,
                                                       baselineUptime: barrier.capturedAtUptime, kind: kind,
                                                       expectedMarked: nil),
               Set(expectedTexts).contains(event.text) {
                result["native_text_\(phase)"] = ["kind": event.kind.rawValue, "text": event.text,
                                                    "uptime": event.uptime, "native_has_marked": event.nativeHasMarked]
                return event
            }
            guard child?.isRunning == true else { throw ProbeError.failed("host exited before native text callback \(phase)") }
            RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        }
        throw ProbeError.failed("native text callback was not observed for phase \(phase)")
    }

    func requireExactlyOneFreshNativeInsert(barrier: NativeTextBarrier) throws {
        let events = try nativeTextEvents().dropFirst(barrier.eventCount).filter {
            $0.uptime > barrier.capturedAtUptime && $0.kind == .insert
        }
        guard events.count == 1, events[0].text == "日本語" else {
            throw ProbeError.failed("commit must have exactly one fresh native-insert(日本語), got \(events.map(\.text))")
        }
    }

    func requireNativeMarked(_ expected: Bool, keyCode: UInt16, phase: String) throws {
        if let acknowledgement = try waitForNativeKey(keyCode: keyCode, phase: phase),
           acknowledgement.nativeHasMarked != expected {
            throw ProbeError.failed("native marked state is incorrect for phase \(phase)")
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
