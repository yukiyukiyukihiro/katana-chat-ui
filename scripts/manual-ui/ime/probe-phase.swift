extension Probe {
    func waitForPhase(name: String, trace: URL, baseline: [String], diagnosticOCR: [String], requireCommit: Bool,
                              permitObservedCommit: Bool = false,
                              nativeExpectation: (NativeTextBarrier, NativeTextEvent.Kind, [String], Bool?)? = nil,
                              frameExpectedMarked: Bool? = nil) throws -> Phase {
        let image = args.artifacts.appendingPathComponent("\(args.host)-\(name).png")
        let composerImage = args.artifacts.appendingPathComponent("\(args.host)-\(name)-composer.png")
        let deadline = Date().addingTimeInterval(30)
        var stability = RenderStability()
        var previousComposerData: Data?
        var previousToken: String?
        var previousCaptureStartedUptime: Double?
        while Date() < deadline {
            guard child?.isRunning == true else { throw ProbeError.failed("host exited while waiting for phase \(name)") }
            let eventsBeforeCapture = try nativeTextEvents()
            let latestBeforeCapture = eventsBeforeCapture.max { ($0.uptime, $0.recordIndex) < ($1.uptime, $1.recordIndex) }
            let globalTokenBefore = latestBeforeCapture.map { "\($0.recordIndex):\($0.uptime):\($0.text):\($0.nativeHasMarked)" } ?? "none"
            let nativeEventBeforeCapture: NativeTextEvent?
            if let nativeExpectation {
                nativeEventBeforeCapture = try NativeTextEvent.selectFresh(
                    try nativeTextEvents(), baselineEventCount: nativeExpectation.0.eventCount,
                    baselineUptime: nativeExpectation.0.capturedAtUptime, kind: nativeExpectation.1,
                    expectedTexts: Set(nativeExpectation.2), expectedMarked: nativeExpectation.3)
                guard nativeEventBeforeCapture != nil else {
                    RunLoop.current.run(until: Date().addingTimeInterval(0.1)); continue
                }
            } else { nativeEventBeforeCapture = nil }
            let captureStartedUptime = ProcessInfo.processInfo.systemUptime
            let captureStartedUnixTime = Date().timeIntervalSince1970
            let screenshotStatus = try runTool("/usr/sbin/screencapture", ["-x", image.path])
            guard screenshotStatus == 0, FileManager.default.fileExists(atPath: image.path) else {
                throw ProbeError.failed("screencapture failed for phase \(name)")
            }
            try requireHeaderInvariant(image: image, phase: name)
            guard try runTool("/usr/sbin/screencapture", ["-x", "-R", composerCapture, composerImage.path]) == 0 else {
                throw ProbeError.failed("composer capture failed for phase \(name)")
            }
            try requireBodyInkInvariant(image: composerImage, phase: name)
            let composerData = try Data(contentsOf: composerImage)
            guard let composerCGImage = try loadCGImage(image: composerImage) else {
                throw ProbeError.failed("composer image could not be decoded for stability")
            }
            let stabilityRegion = bodyRenderGate?.region.pixelBounds
                ?? OCRImageRegion.rowRegion(width: composerCGImage.width, height: composerCGImage.height,
                                             rowCenter: inputRowCenter, baselineHeight: inputRowHeight).pixelBounds
            let canonicalPixels = try rgbaPixels(composerCGImage, region: stabilityRegion)
            let nativeEventAfterCapture: NativeTextEvent?
            let eventsAfterCapture = try nativeTextEvents()
            let latestAfterCapture = eventsAfterCapture.max { ($0.uptime, $0.recordIndex) < ($1.uptime, $1.recordIndex) }
            let globalTokenAfter = latestAfterCapture.map { "\($0.recordIndex):\($0.uptime):\($0.text):\($0.nativeHasMarked)" } ?? "none"
            guard globalTokenBefore == globalTokenAfter else {
                stability = RenderStability(); previousComposerData = nil; previousToken = nil; previousCaptureStartedUptime = nil; continue
            }
            if let nativeExpectation {
                nativeEventAfterCapture = try NativeTextEvent.selectFresh(
                    eventsAfterCapture, baselineEventCount: nativeExpectation.0.eventCount,
                    baselineUptime: nativeExpectation.0.capturedAtUptime, kind: nativeExpectation.1,
                    expectedTexts: Set(nativeExpectation.2), expectedMarked: nativeExpectation.3)
                guard let before = nativeEventBeforeCapture, let after = nativeEventAfterCapture,
                      before.recordIndex == after.recordIndex else {
                    stability = RenderStability(); previousComposerData = nil; previousToken = nil; previousCaptureStartedUptime = nil; continue
                }
            } else { nativeEventAfterCapture = nil }
            if result["runtime_frame_required"] as? Bool == true {
                guard let nativeEvent = nativeEventAfterCapture,
                      let expectedMarked = frameExpectedMarked ?? nativeExpectation?.3 else {
                    throw ProbeError.failed("phase \(name) has no runtime frame baseline")
                }
                let frame = try frameBeforeCapture(nativeEvent: nativeEvent, captureUptime: captureStartedUptime,
                                                   captureUnixTime: captureStartedUnixTime,
                                                   expectedMarked: expectedMarked)
                guard let frame else {
                    if result["runtime_frame_rejected_\(name)"] == nil {
                        let rejected = args.artifacts.appendingPathComponent("\(args.host)-\(name)-before-runtime-frame.png")
                        try composerData.write(to: rejected, options: .atomic)
                        result["runtime_frame_rejected_\(name)"] = [
                            "image": rejected.path, "native_uptime": nativeEvent.uptime,
                            "capture_started_uptime": captureStartedUptime,
                            "capture_started_unix_time": captureStartedUnixTime]
                    }
                    stability = RenderStability(); previousComposerData = nil; previousToken = nil
                    previousCaptureStartedUptime = nil
                    continue
                }
                result["runtime_frame_\(name)"] = ["seq": frame.seq, "observed_at": frame.observed_at,
                                                    "marked": frame.marked, "expected_marked": expectedMarked,
                                                    "native_callback_uptime": nativeEvent.uptime]
            }
            let token = globalTokenAfter
            if previousToken != token { previousComposerData = nil; previousCaptureStartedUptime = nil; stability = RenderStability() }
            previousToken = token
            guard stability.observe(token: token, pixels: canonicalPixels) else {
                if let previousComposerData {
                    try previousComposerData.write(to: args.artifacts.appendingPathComponent("\(args.host)-\(name)-stability-baseline.png"), options: .atomic)
                }
                previousComposerData = composerData
                previousCaptureStartedUptime = captureStartedUptime
                continue
            }
            guard let previousComposerData else { continue }
            try previousComposerData.write(to: args.artifacts.appendingPathComponent("\(args.host)-\(name)-stability-baseline.png"), options: .atomic)
            let snapshot = try recognize(image: composerImage)
            let body = snapshot.filteredBody(rowCenter: inputRowCenter, baselineHeight: inputRowHeight)
            let commands = try completeCommands(at: trace).dropFirst(baseline.count)
            let commandList = Array(commands)
            let nativeEvent: NativeTextEvent?
            let nativePayload: [String: Any]?
            if let nativeExpectation {
                let event = nativeEventAfterCapture
                nativeEvent = event
                nativePayload = event.map { ["kind": $0.kind.rawValue, "text": $0.text,
                                             "record_index": $0.recordIndex,
                                             "uptime": $0.uptime, "native_has_marked": $0.nativeHasMarked,
                                             "fresh_barrier_event_count": nativeExpectation.0.eventCount,
                                             "fresh_barrier_uptime": nativeExpectation.0.capturedAtUptime] }
            } else {
                nativeEvent = nil
                nativePayload = nil
            }
            result["last_observed_phase"] = [
                "name": name, "ocr_all": snapshot.allJSON, "filtered_input_body": body,
                "filtered_input_bounds": snapshot.filteredBoundsJSON(rowCenter: inputRowCenter, baselineHeight: inputRowHeight),
                "commands": commandList, "image": image.path, "composer_image": composerImage.path,
                "native_text": nativePayload ?? NSNull(),
                "capture_started_uptime": captureStartedUptime,
                "capture_started_unix_time": captureStartedUnixTime,
                "previous_capture_started_uptime": previousCaptureStartedUptime ?? NSNull(),
                "capture_ended_uptime": ProcessInfo.processInfo.systemUptime,
                "capture_ended_unix_time": Date().timeIntervalSince1970,
                "native_global_token": globalTokenAfter,
                "stability_count": stability.consecutiveMatches,
                "stability_baseline": args.artifacts.appendingPathComponent("\(args.host)-\(name)-stability-baseline.png").path
            ]
            let diagnosticOCRMatch = diagnosticOCR.isEmpty || snapshot.matchesExpected(diagnosticOCR, rowCenter: inputRowCenter, baselineHeight: inputRowHeight)
            let hasNative = nativeExpectation == nil || nativeEvent != nil
            let hasCommit = commandList.contains("DraftChanged(\"日本語\")")
            let commitCount = commandList.filter { $0 == "DraftChanged(\"日本語\")" }.count
            if permitObservedCommit && !commandList.isEmpty && commandList != ["DraftChanged(\"日本語\")"] {
                throw ProbeError.failed("confirmation observation emitted an unexpected command")
            }
            if !requireCommit && !permitObservedCommit && commandList.contains(where: { $0.contains("DraftChanged") || $0.contains("Submit") }) {
                throw ProbeError.failed("phase \(name) emitted commit or Submit before the expected commit")
            }
            if hasNative && (!requireCommit || (hasCommit && commitCount == 1)) {
                return Phase(json: ["ocr_all": snapshot.allJSON,
                                    "diagnostic_ocr_expected": diagnosticOCR,
                                    "diagnostic_ocr_match": diagnosticOCRMatch,
                                    "filtered_input_body": body,
                                    "filtered_input_bounds": snapshot.filteredBoundsJSON(rowCenter: inputRowCenter, baselineHeight: inputRowHeight),
                                    "image": image.path,
                                    "composer_image": composerImage.path,
                                    "image_sha256": sha256(image), "commands": commandList,
                                    "native_text": nativePayload ?? NSNull(),
                                    "capture_started_uptime": captureStartedUptime,
                                    "capture_started_unix_time": captureStartedUnixTime,
                                    "previous_capture_started_uptime": previousCaptureStartedUptime ?? NSNull(),
                                    "capture_ended_uptime": ProcessInfo.processInfo.systemUptime,
                                    "capture_ended_unix_time": Date().timeIntervalSince1970,
                                    "native_global_token": globalTokenAfter,
                                    "stability_count": stability.consecutiveMatches,
                                    "stability_baseline": args.artifacts.appendingPathComponent("\(args.host)-\(name)-stability-baseline.png").path], commands: commandList)
            }
            RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        }
        throw ProbeError.failed("timed out waiting for phase \(name)")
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
