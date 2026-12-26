extension Probe {
    func frameBeforeCapture(nativeEvent: NativeTextEvent, captureUptime: Double, captureUnixTime: Double,
                                    expectedMarked: Bool) throws -> RuntimeFrameStamp? {
        let path = args.artifacts.appendingPathComponent("\(args.host)-runtime.log")
        let log = try String(contentsOf: path, encoding: .utf8)
        let lines = log.split(separator: "\n", omittingEmptySubsequences: false).dropLast()
        var latest: RuntimeFrameStamp?
        for line in lines where line.hasPrefix("KCU_IME_STATE ") {
            let data = Data(line.dropFirst("KCU_IME_STATE ".count).utf8)
            let frame = try JSONDecoder().decode(RuntimeFrameStamp.self, from: data)
            guard frame.followsNative(callbackUptime: nativeEvent.uptime, captureUptime: captureUptime,
                                      captureUnixTime: captureUnixTime, expectedMarked: expectedMarked) else { continue }
            if let previous = latest, previous.observed_at >= frame.observed_at { continue }
            latest = frame
        }
        return latest
    }

    func completeCommands(at path: URL) throws -> [String] {
        guard let data = try? Data(contentsOf: path), let text = String(data: data, encoding: .utf8) else { return [] }
        let lines = text.split(separator: "\n", omittingEmptySubsequences: false)
        var commands: [String] = []
        for (index, line) in lines.enumerated() {
            if line.isEmpty { continue }
            if index == lines.count - 1 && !text.hasSuffix("\n") { break }
            guard let object = try JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any] else {
                throw ProbeError.failed("malformed complete host trace JSON")
            }
            guard let kind = object["kind"] as? String else { continue }
            if kind == "command" {
                guard let command = object["command"] as? String else { throw ProbeError.failed("command trace record has no command") }
                commands.append(command)
            }
        }
        return commands
    }

    func referenceRemainsMarkedAfterReturn(trace: URL) throws -> Bool {
        let deadline = Date().addingTimeInterval(30)
        while Date() < deadline {
            let text = try String(contentsOf: trace, encoding: .utf8)
            let completeLines = text.split(separator: "\n", omittingEmptySubsequences: false).dropLast()
            for line in completeLines.reversed() where !line.isEmpty {
                guard let object = try JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any] else {
                    throw ProbeError.failed("malformed reference key trace")
                }
                if object["kind"] as? String == "key-event", object["phase"] as? String == "after",
                   object["keyCode"] as? Int == 36,
                   let state = object["state"] as? [String: Any], let marked = state["hasMarkedText"] as? Bool {
                    return marked
                }
            }
            guard child?.isRunning == true else { throw ProbeError.failed("reference exited before Return acknowledgement") }
            RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        }
        throw ProbeError.failed("reference did not acknowledge the first Return")
    }

    func recognize(image: URL, focusInputRow: Bool = true) throws -> OCRSnapshot {
        let request = VNRecognizeTextRequest()
        request.recognitionLanguages = ["ja-JP", "en-US"]
        request.recognitionLevel = .accurate
        request.usesLanguageCorrection = false
        guard let source = CGImageSourceCreateWithURL(image as CFURL, nil),
              let original = CGImageSourceCreateImageAtIndex(source, 0, nil) else {
            throw ProbeError.failed("cannot read original OCR image")
        }
        let region = focusInputRow
            ? OCRImageRegion.rowRegion(width: original.width, height: original.height,
                                       rowCenter: inputRowCenter, baselineHeight: inputRowHeight)
            : OCRImageRegion.fullFrame(width: original.width, height: original.height)
        guard let cropped = original.cropping(to: region.pixelBounds),
              let context = CGContext(data: nil, width: cropped.width * 3, height: cropped.height * 3,
                                      bitsPerComponent: 8, bytesPerRow: 0,
                                      space: CGColorSpaceCreateDeviceRGB(),
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
            throw ProbeError.failed("cannot prepare integer-scaled OCR image")
        }
        // 小さい下線付き日本語の誤読を避ける。原画は保存したまま、画素を補間せず整数拡大する。
        context.interpolationQuality = .none
        context.setFillColor(CGColor(gray: 1, alpha: 1))
        let bounds = CGRect(x: 0, y: 0, width: cropped.width * 3, height: cropped.height * 3)
        context.fill(bounds)
        context.draw(cropped, in: bounds)
        guard let scaled = context.makeImage() else { throw ProbeError.failed("cannot create OCR image") }
        try VNImageRequestHandler(cgImage: scaled, options: [:]).perform([request])
        let observations = request.results?.compactMap { observation -> OCRObservation? in
            guard let candidate = observation.topCandidates(1).first else { return nil }
            return OCRObservation(text: candidate.string,
                                  normalized: normalizeOCR(candidate.string),
                                  boundingBox: region.originalNormalizedBounds(observation.boundingBox))
        } ?? []
        result["last_ocr_region"] = ["pixel_x": region.pixelBounds.minX,
                                      "pixel_y": region.pixelBounds.minY,
                                      "pixel_width": region.pixelBounds.width,
                                      "pixel_height": region.pixelBounds.height,
                                      "scale": 3, "interpolation": "none"]
        return OCRSnapshot(observations: observations)
    }


    func runTool(_ path: String, _ arguments: [String]) throws -> Int32 {
        let process = Process(); process.executableURL = URL(fileURLWithPath: path); process.arguments = arguments
        try process.run(); process.waitUntilExit(); return process.terminationStatus
    }

    func sha256(_ path: URL) -> String {
        guard let data = try? Data(contentsOf: path) else { return "" }
        return SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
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
