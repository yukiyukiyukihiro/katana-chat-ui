import Foundation

enum NativeKeyAcknowledgementTestError: Error, CustomStringConvertible {
    case assertion(String)

    var description: String {
        switch self {
        case let .assertion(message): message
        }
    }
}

@main
struct NativeKeyAcknowledgementTests {
    static func main() {
        let output = CommandLine.arguments.dropFirst().first(where: { $0.hasPrefix("--result=") })
            .map { URL(fileURLWithPath: String($0.dropFirst("--result=".count))) }
            ?? URL(fileURLWithPath: "/tmp/kcu-native-key-ack-test-result.json")
        do {
            try runAll()
            try write(["status": "passed", "exit": 0], to: output)
            print("native key acknowledgement tests passed: \(output.path)")
            exit(0)
        } catch {
            try? write(["status": "failed", "exit": 1, "error": String(describing: error)], to: output)
            fputs("native key acknowledgement tests failed: \(error)\n", stderr)
            exit(1)
        }
    }

    static func line(_ dictionary: [String: Any]) throws -> Data {
        try JSONSerialization.data(withJSONObject: dictionary) + Data([0x0a])
    }

    static func require<T>(_ value: T?, _ message: String) throws -> T {
        guard let value else { throw NativeKeyAcknowledgementTestError.assertion(message) }
        return value
    }

    static func expect(_ condition: Bool, _ message: String) throws {
        guard condition else { throw NativeKeyAcknowledgementTestError.assertion(message) }
    }

    static func expectThrows(_ data: Data, _ message: String) throws {
        do {
            _ = try NativeKeyAcknowledgement.parseJSONL(data)
            throw NativeKeyAcknowledgementTestError.assertion(message)
        } catch is NativeKeyAcknowledgement.ParseError {
            return
        }
    }

    static func write(_ value: [String: Any], to path: URL) throws {
        let data = try JSONSerialization.data(withJSONObject: value, options: [.prettyPrinted, .sortedKeys])
        try data.write(to: path, options: .atomic)
    }
}
