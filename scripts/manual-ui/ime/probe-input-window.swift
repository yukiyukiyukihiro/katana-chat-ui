extension Probe {
    func launchHost(state: URL, trace: URL) throws {
        let process = Process()
        process.executableURL = args.binary
        process.currentDirectoryURL = state
        process.environment = ["PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "KCU_TRACE_PATH": trace.path,
                               "KCU_IME_STATE_TRACE": "1"]
        // OSの入力方式はrunner本来のprofileを使い、アプリ固有状態はcurrentDirectoryへ分離する。
        for key in ["HOME", "TMPDIR", "LANG", "LC_ALL", "__CF_USER_TEXT_ENCODING"] {
            process.environment?[key] = ProcessInfo.processInfo.environment[key]
        }
        if args.host == "floem" {
            let renderer = ProcessInfo.processInfo.environment["KCU_IME_FLOEM_RENDERER"] ?? "default"
            guard ["default", "tiny-skia"].contains(renderer) else {
                throw ProbeError.usage("KCU_IME_FLOEM_RENDERER must be default or tiny-skia")
            }
            if renderer == "tiny-skia" { process.environment?["FLOEM_FORCE_TINY_SKIA"] = "1" }
            result["floem_renderer"] = renderer
            if let control = ProcessInfo.processInfo.environment["KCU_IME_FLOEM_RENDERER_CONTROL"] {
                guard control == "1" else {
                    throw ProbeError.usage("KCU_IME_FLOEM_RENDERER_CONTROL must be 1 when set")
                }
                process.environment?["KCU_IME_FLOEM_RENDERER_CONTROL"] = control
                for key in ["GITHUB_ACTIONS", "RUNNER_OS"] {
                    process.environment?[key] = ProcessInfo.processInfo.environment[key]
                }
                result["floem_renderer_control"] = true
            }
        }
        result["application_state_root"] = state.path
        if ["appkit", "egui-reference"].contains(args.host) {
            // 親で確認済みの公開CI識別子だけを比較器へ引き継ぎ、認証環境は渡さない。
            for key in ["GITHUB_ACTIONS", "RUNNER_OS"] {
                process.environment?[key] = ProcessInfo.processInfo.environment[key]
            }
        }
        if args.host == "appkit", let source = ProcessInfo.processInfo.environment["KCU_REFERENCE_CONTEXT_SOURCE"] {
            guard source == "com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese" else {
                throw ProbeError.usage("unsupported reference context source")
            }
            process.environment?["KCU_REFERENCE_CONTEXT_SOURCE"] = source
        }
        try configureNativeObserver(process)
        guard let childEnvironment = process.environment else {
            throw ProbeError.failed("isolated native environment is unavailable")
        }
        result["native_environment_keys"] = childEnvironment.keys.sorted()
        result["runtime_frame_required"] = args.host == "floem"
        let logURL = args.artifacts.appendingPathComponent("\(args.host)-runtime.log")
        guard FileManager.default.createFile(atPath: logURL.path, contents: nil) else {
            throw ProbeError.failed("runtime diagnostic log could not be created")
        }
        let log = try FileHandle(forWritingTo: logURL)
        result["runtime_log"] = logURL.path
        process.standardOutput = log
        process.standardError = log
        try process.run()
        child = process
    }

    func focusOwnWindow() throws {
        let (_, _, origin, extent) = try waitForOwnWindow()
        composerPoint = CGPoint(x: origin.x + extent.width / 2, y: origin.y + extent.height - 120)
        // 小さいrunner画面では入力欄が中央半分より広くなるため、可視window幅を採取する。
        let captureLeft = max(0, origin.x)
        let captureRight = min(origin.x + extent.width, NSScreen.main?.frame.maxX ?? origin.x + extent.width)
        guard captureRight > captureLeft else { throw ProbeError.failed("host window is outside the visible display") }
        composerCapture = "\(Int(captureLeft)),\(Int(origin.y + extent.height - 180)),\(Int(captureRight - captureLeft)),140"
        result["window"] = ["position": [origin.x, origin.y], "size": [extent.width, extent.height],
                             "composer_point": [composerPoint.x, composerPoint.y]]
        result["composer_capture_rect"] = composerCapture
    }

    func selectJapanese() throws {
        try assertOwnHostFrontmost(requireInputSource: false)
        result["input_activation_order"] = "focus and capture empty composer, select Japanese, verify focused empty composer again"
        originalInputSource = TISCopyCurrentKeyboardInputSource()?.takeRetainedValue()
        let list = TISCreateInputSourceList(nil, true)?.takeRetainedValue() as NSArray? ?? []
        var sources: [String: TISInputSource] = [:]
        var availableIDs: [String] = []
        for case let source as TISInputSource in list {
            if let id = inputSourceID(source) {
                availableIDs.append(id)
                sources[id] = source
            }
        }
        result["input_source_ids"] = availableIDs
        let preferred = ["com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese", "com.apple.inputmethod.Kotoeri.Japanese"]
        guard let sourceID = preferred.first(where: { sources[$0] != nil }),
              let source = sources[sourceID] else { throw ProbeError.blocked("Kotoeri Japanese input source is unavailable") }
        let parentID = String(sourceID.dropLast(".Japanese".count))
        guard let parent = sources[parentID] else { throw ProbeError.blocked("Kotoeri parent input method is unavailable") }
        // Carbonの仕様上、入力modeを選択する前に親の入力方式を有効にする必要がある。
        let parentStatus = TISEnableInputSource(parent)
        result["parent_input_method"] = ["id": parentID, "enable_status": parentStatus]
        guard parentStatus == noErr else { throw ProbeError.blocked("parent TISEnableInputSource failed: \(parentStatus)") }
        let enableStatus = TISEnableInputSource(source)
        result["mode_enable_status"] = enableStatus
        guard enableStatus == noErr else { throw ProbeError.blocked("mode TISEnableInputSource failed: \(enableStatus)") }
        if ProcessInfo.processInfo.environment["KCU_IME_ACTIVATION_MENU"] == "1" {
            guard let child else { throw ProbeError.failed("input menu has no target host") }
            // 背景TIS選択を先行させず、本来の入力メニューの経路だけを比較する。
            try selectJapaneseFromInputMenu(expectedHostPID: child.processIdentifier, artifactDirectory: args.artifacts)
            let currentID = try waitForSelectedInputSource(expected: sourceID)
            selectedInputSourceID = currentID
            result["selected_input_source"] = currentID
            result["input_source_activation_method"] = "system-input-menu"
            try focusOwnWindow()
            return
        }
        let selectStatus = TISSelectInputSource(source)
        result["mode_select_status"] = selectStatus
        guard selectStatus == noErr else { throw ProbeError.blocked("TISSelectInputSource failed: \(selectStatus)") }
        let activationMethod = ProcessInfo.processInfo.environment["KCU_IME_ACTIVATION_METHOD"] ?? "tis"
        guard ["tis", "shortcut"].contains(activationMethod) else {
            throw ProbeError.usage("KCU_IME_ACTIVATION_METHOD must be tis or shortcut")
        }
        result["input_source_activation_method"] = activationMethod
        if activationMethod == "shortcut" {
            guard let romanSource = sources["com.apple.keylayout.US"] else {
                throw ProbeError.blocked("US input source is unavailable for shortcut comparison")
            }
            let romanStatus = TISSelectInputSource(romanSource)
            result["shortcut_initial_roman_status"] = romanStatus
            guard romanStatus == noErr else { throw ProbeError.blocked("cannot select US before input shortcut") }
            _ = try waitForSelectedInputSource(expected: "com.apple.keylayout.US")
            try sendInputSourceShortcut()
        }
        let currentID = try waitForSelectedInputSource(expected: inputSourceID(source) ?? "")
        selectedInputSourceID = currentID
        result["selected_input_source"] = currentID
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
