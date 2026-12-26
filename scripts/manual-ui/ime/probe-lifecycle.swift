extension Probe {
    func run() throws {
        guard ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] == "true",
              ProcessInfo.processInfo.environment["RUNNER_OS"] == "macOS" else {
            throw ProbeError.blocked("must run only on a GitHub Actions macOS runner")
        }
        confirmationMode = ProcessInfo.processInfo.environment["KCU_IME_CONFIRMATION"] ?? "one"
        guard ["one", "observed"].contains(confirmationMode) else {
            throw ProbeError.usage("KCU_IME_CONFIRMATION must be one or observed")
        }
        try FileManager.default.createDirectory(at: args.artifacts, withIntermediateDirectories: false)
        let state = args.artifacts.appendingPathComponent("state", isDirectory: true)
        try FileManager.default.createDirectory(at: state, withIntermediateDirectories: false)
        let trace = args.artifacts.appendingPathComponent("\(args.host)-host.jsonl")
        result["host"] = args.host
        result["confirmation_mode"] = confirmationMode
        result["key_hold_milliseconds"] = args.keyHoldMilliseconds
        result["binary"] = args.binary.path
        result["artifacts"] = args.artifacts.path
        result["trace"] = trace.path
        result["started_at"] = ISO8601DateFormatter().string(from: Date())

        do {
            try permissionPreflight()
            try launchHost(state: state, trace: trace)
            try focusOwnWindow()
            try clickComposer()
            try captureInitialComposer()
            let baseline = try completeCommands(at: trace)
            try selectJapanese()
            try assertOwnHostFrontmost()
            try captureInitialComposer()
            try prepareNativeInputContext()
            try prepareHeaderRenderGate()
            try prepareBodyRenderGate()
            let activation = ProcessInfo.processInfo.environment["KCU_IME_ACTIVATION_KEY"] ?? "none"
            guard ["none", "kana"].contains(activation) else {
                throw ProbeError.usage("KCU_IME_ACTIVATION_KEY must be none or kana")
            }
            result["native_input_activation"] = activation
            if activation == "kana" {
                try sendKey(CGKeyCode(kVK_JIS_Kana))
            }
            let preeditBarrier = try nativeTextBarrier()
            try sendTextKeys([45, 34, 4, 31, 45, 5, 31])
            try requireNativeMarked(true, keyCode: 31, phase: "preedit")
            let preedit = try waitForPhase(name: "preedit", trace: trace, baseline: baseline,
                                            diagnosticOCR: [], requireCommit: false,
                                            nativeExpectation: (preeditBarrier, .preedit, ["にほんご", "日本語"], true))
            let candidateBarrier = try nativeTextBarrier()
            try sendKey(49)
            try requireNativeMarked(true, keyCode: 49, phase: "candidate")
            let candidateText = try waitForLatestNativeText(barrier: candidateBarrier, kind: .preedit, marked: true)
            guard !candidateText.text.isEmpty else { throw ProbeError.failed("candidate callback text is empty") }
            _ = try waitForPhase(name: "candidate", trace: trace, baseline: baseline,
                                 diagnosticOCR: [], requireCommit: false,
                                 nativeExpectation: (candidateBarrier, .preedit, [candidateText.text], true))
            var conversionBarrier = candidateBarrier
            if candidateText.text != "日本語" {
                let previousCandidateBarrier = try nativeTextBarrier()
                try sendKey(126)
                try requireNativeMarked(true, keyCode: 126, phase: "candidate-previous")
                _ = try waitForNativeText(barrier: previousCandidateBarrier, kind: .preedit,
                                           expectedTexts: ["日本語"], marked: true, phase: "candidate-previous")
                conversionBarrier = previousCandidateBarrier
                result["candidate_navigation"] = ["from": candidateText.text, "key": "Up", "to": "日本語"]
            }
            let conversion = try waitForPhase(name: "conversion", trace: trace, baseline: baseline,
                                               diagnosticOCR: [], requireCommit: false,
                                               nativeExpectation: (conversionBarrier, .preedit, ["日本語"], true))
            let beforeFirstReturn = try completeCommands(at: trace)
            result["commands_before_first_return"] = Array(beforeFirstReturn.dropFirst(baseline.count))
            guard beforeFirstReturn == baseline else {
                throw ProbeError.failed("host command arrived before the first confirmation Return")
            }
            let returnBarrier = try nativeTextBarrier()
            try sendKey(36)
            result["confirmation_return_count"] = 1
            if confirmationMode == "observed" {
                guard let firstAcknowledgement = try waitForNativeKey(keyCode: 36, phase: "first-return") else {
                    throw ProbeError.blocked("observed confirmation requires native key-processing acknowledgement")
                }
                let firstReturnNative: (NativeTextBarrier, NativeTextEvent.Kind, [String], Bool?)?
                if args.host == "floem" {
                    // Returnで未確定状態が続く場合は、最新の変換callbackを基準にする。
                    firstReturnNative = firstAcknowledgement.nativeHasMarked
                        ? (conversionBarrier, .preedit, ["日本語"], true)
                        : (returnBarrier, .insert, ["日本語"], nil)
                } else { firstReturnNative = nil }
                let firstReturn = try waitForPhase(name: "first-return", trace: trace, baseline: beforeFirstReturn,
                                                  diagnosticOCR: ["日本語"], requireCommit: false, permitObservedCommit: true,
                                                  nativeExpectation: firstReturnNative,
                                                  frameExpectedMarked: firstAcknowledgement.nativeHasMarked)
                result["first_return_phase"] = firstReturn.json
                let beforeAdditionalReturn = Array(try completeCommands(at: trace).dropFirst(beforeFirstReturn.count))
                result["commands_before_additional_return"] = beforeAdditionalReturn
                guard beforeAdditionalReturn.isEmpty || beforeAdditionalReturn == ["DraftChanged(\"日本語\")"] else {
                    throw ProbeError.failed("unexpected command arrived before the additional Return")
                }
                if firstAcknowledgement.nativeHasMarked {
                    guard beforeAdditionalReturn.isEmpty else {
                        throw ProbeError.failed("draft committed while the native input client remained marked")
                    }
                    try sendKey(36)
                    result["confirmation_return_count"] = 2
                    try requireNativeMarked(false, keyCode: 36, phase: "final-return")
                }
            } else if ProcessInfo.processInfo.environment["KCU_REFERENCE_EXTRA_RETURN"] == "1" {
                guard args.host == "appkit" else {
                    throw ProbeError.usage("extra Return diagnosis is limited to the standard AppKit reference")
                }
                let remainedMarked = try referenceRemainsMarkedAfterReturn(trace: trace)
                result["reference_first_return_remained_marked"] = remainedMarked
                if remainedMarked {
                    try sendKey(36)
                    result["confirmation_return_count"] = 2
                }
                result["reference_extra_return_sent"] = remainedMarked
            }
            try requireNativeMarked(false, keyCode: 36, phase: "committed")
            _ = try waitForNativeTextAnyState(barrier: returnBarrier, kind: .insert,
                                               expectedTexts: ["日本語"], phase: "commit-insert")
            // insertText直後のnative markedは残り得るため、確定frameのfalseとは分ける。
            let committed = try waitForPhase(name: "committed", trace: trace, baseline: baseline,
                                              diagnosticOCR: ["日本語"], requireCommit: true,
                                              nativeExpectation: (returnBarrier, .insert, ["日本語"], nil),
                                              frameExpectedMarked: false)
            guard committed.commands.filter({ $0.contains("DraftChanged") }) == ["DraftChanged(\"日本語\")"],
                  !committed.commands.contains(where: { $0.contains("Submit") }) else {
                throw ProbeError.failed("commit trace is not exactly one DraftChanged(日本語) with no Submit")
            }
            try requireExactlyOneFreshNativeInsert(barrier: returnBarrier)
            let committedBaseline = try completeCommands(at: trace)
            let cancelBarrier = try nativeTextBarrier()
            try sendTextKeys([17, 14, 1, 32, 17, 31])
            try requireNativeMarked(true, keyCode: 31, phase: "cancel-preedit")
            let cancelPreedit = try waitForPhase(name: "cancel-preedit", trace: trace, baseline: committedBaseline,
                                                  diagnosticOCR: [], requireCommit: false,
                                                  nativeExpectation: (cancelBarrier, .preedit, ["てすと", "テスト"], true))
            let cancelledBarrier = try nativeTextBarrier()
            try sendKey(53)
            try sendKey(53)
            result["cancel_key_sequence"] = ["Escape", "Escape"]
            try captureDiagnosticImage(name: "after-cancel-keys")
            try requireNativeMarked(false, keyCode: 53, phase: "cancelled")
            _ = try waitForNativeText(barrier: cancelledBarrier, kind: .preedit,
                                       expectedTexts: [""], marked: false, phase: "cancelled")
            let cancelled = try waitForPhase(name: "cancelled", trace: trace, baseline: committedBaseline,
                                              diagnosticOCR: ["日本語"], requireCommit: false,
                                              nativeExpectation: (cancelledBarrier, .preedit, [""], false))
            guard cancelled.commands.isEmpty,
                  cancelPreedit.commands.filter({ $0.contains("DraftChanged") }).isEmpty else {
                throw ProbeError.failed("Escape changed the committed draft or emitted DraftChanged")
            }
            result["status"] = "contracts_passed_visual_pending"
            result["contract_status"] = "passed"
            result["visual_review_status"] = "required"
            result["phases"] = ["preedit": preedit.json, "conversion": conversion.json,
                                 "committed": committed.json, "cancel_preedit": cancelPreedit.json,
                                 "cancelled": cancelled.json]
        } catch {
            result["status"] = (error as? ProbeError).map { if case .blocked = $0 { return "blocked" }; return "failed" } ?? "failed"
            result["error"] = String(describing: error)
            if child?.isRunning == true {
                do { try captureDiagnosticImage(name: "failure") }
                catch { result["failure_capture_error"] = String(describing: error) }
            }
            throw error
        }
    }

    func finish() {
        if let child, child.isRunning { child.terminate() }
        let deadline = Date().addingTimeInterval(5)
        while child?.isRunning == true && Date() < deadline {
            RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        }
        if let child, child.isRunning { kill(child.processIdentifier, SIGKILL); child.waitUntilExit() }
        if let source = originalInputSource { _ = TISSelectInputSource(source) }
        result["finished_at"] = ISO8601DateFormatter().string(from: Date())
        let output = args.artifacts.appendingPathComponent("\(args.host)-result.json")
        if let data = try? JSONSerialization.data(withJSONObject: result, options: [.prettyPrinted, .sortedKeys]) {
            try? data.write(to: output, options: .atomic)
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
