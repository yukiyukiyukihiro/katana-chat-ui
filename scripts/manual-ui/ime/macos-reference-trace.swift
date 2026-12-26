import AppKit
import Foundation

final class TraceWriter {
    private let handle: FileHandle

    init(path: String) throws {
        guard path.hasPrefix("/") else { throw ReferenceError.failed("KCU_TRACE_PATH must be absolute") }
        let url = URL(fileURLWithPath: path)
        guard FileManager.default.fileExists(atPath: url.deletingLastPathComponent().path) else {
            throw ReferenceError.failed("trace parent directory does not exist")
        }
        guard FileManager.default.createFile(atPath: url.path, contents: nil) else {
            throw ReferenceError.failed("cannot create native reference trace")
        }
        handle = try FileHandle(forWritingTo: url)
    }

    func write(_ value: [String: Any]) {
        var value = value
        value["uptime"] = ProcessInfo.processInfo.systemUptime
        do {
            let data = try JSONSerialization.data(withJSONObject: value)
            try handle.write(contentsOf: data)
            try handle.write(contentsOf: Data([0x0a]))
            try handle.synchronize()
        } catch {
            fputs("native reference trace write failed: \(error)\n", stderr)
            exit(1)
        }
    }

    func close() { try? handle.close() }
}
