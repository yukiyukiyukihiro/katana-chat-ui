extension Probe {
    func captureDiagnosticImage(name: String) throws {
        let image = args.artifacts.appendingPathComponent("\(args.host)-\(name).png")
        guard try runTool("/usr/sbin/screencapture", ["-x", image.path]) == 0 else {
            throw ProbeError.failed("diagnostic screenshot failed for \(name)")
        }
        result["image_\(name)"] = ["path": image.path, "sha256": sha256(image)]
    }

    struct Phase {
        let json: [String: Any]
        let commands: [String]
    }

    func captureInitialComposer() throws {
        let image = args.artifacts.appendingPathComponent("\(args.host)-initial-composer.png")
        let deadline = Date().addingTimeInterval(30)
        while Date() < deadline {
            guard try runTool("/usr/sbin/screencapture", ["-x", "-R", composerCapture, image.path]) == 0 else {
                throw ProbeError.failed("initial composer capture failed")
            }
            let snapshot = try recognize(image: image, focusInputRow: false)
            if let placeholder = snapshot.observations.first(where: { $0.normalized == "askanything" }) {
                inputRowCenter = placeholder.boundingBox.midY
                inputRowHeight = placeholder.boundingBox.height
                result["initial_composer"] = ["image": image.path,
                                               "ocr_all": snapshot.allJSON,
                                               "filtered_input_body": placeholder.normalized,
                                               "filtered_input_bounds": [placeholder.boundingBoxJSON]]
                return
            }
            RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        }
        throw ProbeError.failed("Ask anything placeholder did not become visible in the composer row")
    }

    func prepareHeaderRenderGate() throws {
        guard ["egui", "floem", "gpui"].contains(args.host) else { return }
        let image = args.artifacts.appendingPathComponent("\(args.host)-header-baseline.png")
        guard try runTool("/usr/sbin/screencapture", ["-x", image.path]) == 0 else {
            throw ProbeError.failed("header baseline screenshot failed")
        }
        guard let contentRect = nativeContentRect else {
            throw ProbeError.failed("native mode-ready did not provide window content rect")
        }
        guard let cgImage = try loadCGImage(image: image) else {
            throw ProbeError.failed("header baseline image could not be loaded")
        }
        var displayCount: UInt32 = 0
        let screenBounds = CGDisplayBounds(CGMainDisplayID())
        guard CGGetActiveDisplayList(0, nil, &displayCount) == .success,
              displayCount == 1, screenBounds.origin == .zero else {
            throw ProbeError.blocked("header fixture requires one display at the main origin")
        }
        let region = RenderGateRegion.fromContentHeader(contentRect: contentRect, screenBounds: screenBounds,
                                                        width: cgImage.width, height: cgImage.height)
        let pixels = try rgbaPixels(cgImage, region: region.pixelBounds)
        let darkPixels = RenderGate.darkPixelCount(pixels)
        guard darkPixels >= 20 else {
            throw ProbeError.failed("header baseline marker is not numerically visible")
        }
        headerRenderGate = HeaderRenderGate(region: region, baselinePixels: pixels, baselineDarkPixels: darkPixels)
        result["header_render_gate"] = ["image": image.path,
                                         "region": ["x": region.pixelBounds.minX, "y": region.pixelBounds.minY,
                                                     "width": region.pixelBounds.width, "height": region.pixelBounds.height],
                                         "baseline_dark_pixels": darkPixels]
    }

    func requireHeaderInvariant(image: URL, phase: String) throws {
        guard let headerRenderGate else { return }
        guard let current = try loadCGImage(image: image) else {
            throw ProbeError.failed("header phase image could not be loaded for \(phase)")
        }
        let pixels = try rgbaPixels(current, region: headerRenderGate.region.pixelBounds)
        let comparison = RenderGate.compare(headerRenderGate.baselinePixels, pixels)
        result["header_render_\(phase)"] = ["sample_count": comparison.sampleCount,
                                               "mismatch_count": comparison.mismatchCount,
                                               "mismatch_ratio": comparison.mismatchRatio,
                                               "baseline_dark_pixels": headerRenderGate.baselineDarkPixels]
        guard comparison.passes else {
            throw ProbeError.failed("header render invariant disappeared during \(phase)")
        }
    }

    func prepareBodyRenderGate() throws {
        guard ["egui", "floem", "gpui"].contains(args.host) else { return }
        let image = args.artifacts.appendingPathComponent("\(args.host)-initial-composer.png")
        guard let cgImage = try loadCGImage(image: image) else {
            throw ProbeError.failed("initial composer image could not be loaded for body gate")
        }
        let region = OCRImageRegion.rowRegion(width: cgImage.width, height: cgImage.height,
                                               rowCenter: inputRowCenter, baselineHeight: inputRowHeight)
        let pixels = try rgbaPixels(cgImage, region: region.pixelBounds)
        let darkPixels = RenderGate.darkPixelCount(pixels)
        guard darkPixels >= 30 else {
            throw ProbeError.failed("composer body baseline is not numerically visible")
        }
        bodyRenderGate = BodyRenderGate(region: region, baselineDarkPixels: darkPixels)
        result["body_render_gate"] = ["region": ["x": region.pixelBounds.minX,
                                                   "y": region.pixelBounds.minY,
                                                   "width": region.pixelBounds.width,
                                                   "height": region.pixelBounds.height],
                                       "baseline_dark_pixels": darkPixels]
    }

    func requireBodyInkInvariant(image: URL, phase: String) throws {
        guard let bodyRenderGate else { return }
        guard let current = try loadCGImage(image: image) else {
            throw ProbeError.failed("composer body image could not be loaded during \(phase)")
        }
        let pixels = try rgbaPixels(current, region: bodyRenderGate.region.pixelBounds)
        let darkPixels = RenderGate.darkPixelCount(pixels)
        result["body_render_\(phase)"] = ["dark_pixels": darkPixels,
                                             "minimum_dark_pixels": 30,
                                             "baseline_dark_pixels": bodyRenderGate.baselineDarkPixels]
        guard darkPixels >= 30 else {
            throw ProbeError.failed("composer body render is blank during \(phase)")
        }
    }

    func loadCGImage(image: URL) throws -> CGImage? {
        guard let source = CGImageSourceCreateWithURL(image as CFURL, nil) else { return nil }
        return CGImageSourceCreateImageAtIndex(source, 0, nil)
    }

    func rgbaPixels(_ image: CGImage, region: CGRect) throws -> [UInt8] {
        guard region.minX.isFinite, region.minY.isFinite, region.width.isFinite, region.height.isFinite,
              region.minX.rounded() == region.minX, region.minY.rounded() == region.minY,
              region.width.rounded() == region.width, region.height.rounded() == region.height,
              region.minX >= 0, region.minY >= 0, region.width > 0, region.height > 0,
              region.maxX <= CGFloat(image.width), region.maxY <= CGFloat(image.height) else {
            throw ProbeError.failed("screenshot ROI is outside the image")
        }
        let width = Int(region.width), height = Int(region.height)
        guard width <= Int.max / height / 4,
              let cropped = image.cropping(to: region), cropped.width == width, cropped.height == height else {
            throw ProbeError.failed("screenshot ROI could not be cropped safely")
        }
        var pixels = [UInt8](repeating: 0, count: width * height * 4)
        let rendered = pixels.withUnsafeMutableBytes { buffer -> Bool in
            guard let context = CGContext(data: buffer.baseAddress, width: width, height: height,
                                          bitsPerComponent: 8, bytesPerRow: width * 4,
                                          space: CGColorSpaceCreateDeviceRGB(),
                                          bitmapInfo: CGBitmapInfo.byteOrder32Big.rawValue | CGImageAlphaInfo.premultipliedLast.rawValue) else {
                return false
            }
            context.draw(cropped, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        guard rendered else { throw ProbeError.failed("screenshot ROI could not be decoded as RGBA") }
        return pixels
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
