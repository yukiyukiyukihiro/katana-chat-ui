import AppKit
import ApplicationServices
import Carbon
import CoreGraphics
import CoreFoundation
import CryptoKit
import Foundation
import ImageIO
import Vision

enum ProbeError: Error, CustomStringConvertible {
    case usage(String)
    case blocked(String)
    case failed(String)

    var description: String {
        switch self {
        case let .usage(message), let .blocked(message), let .failed(message): message
        }
    }
}

struct Arguments {
    let binary: URL
    let artifacts: URL
    let host: String
    let keyHoldMilliseconds: Int

    init() throws {
        let values = Array(CommandLine.arguments.dropFirst())
        guard [6, 8].contains(values.count),
              values[0] == "--binary",
              values[2] == "--artifacts",
              values[4] == "--host",
              ["egui", "floem", "gpui", "appkit", "egui-reference"].contains(values[5]) else {
            throw ProbeError.usage("usage: macos-probe --binary ABS --artifacts ABS --host HOST [--key-hold-ms {0|50}]")
        }
        if values.count == 8 {
            guard values[6] == "--key-hold-ms", ["0", "50"].contains(values[7]) else {
                throw ProbeError.usage("--key-hold-ms must be 0 or 50")
            }
        }
        keyHoldMilliseconds = values.count == 8 && values[7] == "50" ? 50 : 0
        guard values[1].hasPrefix("/"), values[3].hasPrefix("/") else {
            throw ProbeError.usage("--binary and --artifacts must be absolute paths")
        }
        binary = URL(fileURLWithPath: values[1]).standardizedFileURL
        artifacts = URL(fileURLWithPath: values[3]).standardizedFileURL
        host = values[5]
        guard FileManager.default.isExecutableFile(atPath: binary.path) else {
            throw ProbeError.failed("binary is not executable: \(binary.path)")
        }
        guard !FileManager.default.fileExists(atPath: artifacts.path) else {
            throw ProbeError.failed("artifacts directory must not already exist: \(artifacts.path)")
        }
        let expectedBinary = host == "egui-reference" ? "ime_reference" : "manual-host-\(host)"
        guard binary.lastPathComponent == expectedBinary else {
            throw ProbeError.failed("binary name must be \(expectedBinary)")
        }
    }
}

final class Probe {
    struct NativeTextBarrier {
        let eventCount: Int
        let capturedAtUptime: Double
    }

    struct HeaderRenderGate {
        let region: RenderGateRegion
        let baselinePixels: [UInt8]
        let baselineDarkPixels: Int
    }

    struct BodyRenderGate {
        let region: OCRImageRegion
        let baselineDarkPixels: Int
    }

    let args: Arguments
    var result: [String: Any] = ["status": "running"]
    var child: Process?
    var originalInputSource: TISInputSource?
    var selectedInputSourceID = ""
    var composerPoint = CGPoint.zero
    var composerCapture = ""
    var inputRowCenter: CGFloat = 0
    var inputRowHeight: CGFloat = 0
    var postedKeys: [[String: Any]] = []
    var nativeTrace: URL?
    var nativePrepareRequest: URL?
    var confirmationMode = "one"
    var headerRenderGate: HeaderRenderGate?
    var bodyRenderGate: BodyRenderGate?
    var nativeContentRect: CGRect?

    init(args: Arguments) { self.args = args }


}
