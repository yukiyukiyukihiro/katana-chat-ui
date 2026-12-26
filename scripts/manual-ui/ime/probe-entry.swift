import AppKit
import ApplicationServices
import CoreGraphics
import Foundation

func runnerPreflight() throws {
    guard ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] == "true",
          ProcessInfo.processInfo.environment["RUNNER_OS"] == "macOS" else {
        throw ProbeError.blocked("must run only on a GitHub Actions macOS runner")
    }
    guard CGPreflightPostEventAccess() else { throw ProbeError.blocked("PostEvent TCC permission unavailable") }
    guard AXIsProcessTrusted() else { throw ProbeError.blocked("Accessibility TCC permission unavailable") }
    guard CGPreflightScreenCaptureAccess() else { throw ProbeError.blocked("ScreenCapture TCC permission unavailable") }
}

@main
struct MacOSIMEProbeMain {
    static func main() {
        do {
            if CommandLine.arguments.count == 3, CommandLine.arguments[1] == "--preflight" {
                // ローカル実行では権限照会もファイル書込みも行わない。
                guard ProcessInfo.processInfo.environment["GITHUB_ACTIONS"] == "true",
                      ProcessInfo.processInfo.environment["RUNNER_OS"] == "macOS" else {
                    throw ProbeError.blocked("must run only on a GitHub Actions macOS runner")
                }
                let output = URL(fileURLWithPath: CommandLine.arguments[2])
                do {
                    try runnerPreflight()
                    try JSONSerialization.data(withJSONObject: ["status": "passed"]).write(to: output)
                } catch {
                    try JSONSerialization.data(withJSONObject: ["status": "blocked", "error": String(describing: error)]).write(to: output)
                    throw error
                }
                exit(0)
            }
            let probe = try Probe(args: Arguments())
            defer { probe.finish() }
            try probe.run()
        } catch let error as ProbeError {
            fputs("macOS IME probe \(error)\n", stderr)
            if case .blocked = error { exit(77) }
            exit(1)
        } catch {
            fputs("macOS IME probe \(error)\n", stderr)
            exit(1)
        }
    }
}
