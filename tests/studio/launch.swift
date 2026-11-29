import AppKit
import Darwin
import Foundation

// Launch the real, signed app through Launch Services. A fresh project's appearance in
// the app's recent list proves its Finder event reached the Rust WDoc reader and returned.
func fail(_ message: String) -> Never {
  FileHandle.standardError.write(Data((message + "\n").utf8))
  exit(1)
}
let args = CommandLine.arguments
let fromCLI = args.count == 4 && args[3] == "--cli"
guard args.count == 3 || fromCLI else { fail("studio-launch-check APP FRESH_WDOC [--cli]") }
let bundle = URL(fileURLWithPath: args[1]).standardizedFileURL
let project = URL(fileURLWithPath: args[2]).standardizedFileURL.resolvingSymlinksInPath()
let domain = "org.pixelronin.studio" as CFString
let start = Date()
func sameFile(_ a: URL, _ b: URL) -> Bool {
  var left = stat()
  var right = stat()
  return stat(a.path, &left) == 0 && stat(b.path, &right) == 0
    && left.st_dev == right.st_dev && left.st_ino == right.st_ino
}
func projectSeen() -> Bool {
  CFPreferencesAppSynchronize(domain)
  let paths = CFPreferencesCopyAppValue("RecentProjects" as CFString, domain) as? [String] ?? []
  return paths.contains { sameFile(URL(fileURLWithPath: $0), project) }
}
guard !projectSeen() else { fail("Use a newly named test WDoc for the cold launch check.") }
var launched: NSRunningApplication?
var launchError: Error?
func runningCopy() -> NSRunningApplication? {
  NSRunningApplication.runningApplications(withBundleIdentifier: domain as String).first { app in
    app.bundleURL.map { sameFile($0, bundle) } == true
  }
}
if fromCLI {
  guard runningCopy() == nil else { fail("The relocated test app is already running.") }
  let cli = Process()
  cli.executableURL = bundle.appendingPathComponent("Contents/Resources/SDK/bin/pixelronin")
  cli.arguments = ["--json", "studio", project.path]
  let output = Pipe()
  cli.standardOutput = output
  do { try cli.run() } catch { fail(error.localizedDescription) }
  let data = output.fileHandleForReading.readDataToEndOfFile()
  cli.waitUntilExit()
  guard cli.terminationStatus == 0,
    let result = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
    let value = result["data"] as? [String: Any], let path = value["application"] as? String,
    sameFile(URL(fileURLWithPath: path), bundle)
  else { fail("The embedded CLI did not launch the relocated app.") }
} else {
  let config = NSWorkspace.OpenConfiguration()
  config.createsNewApplicationInstance = true
  config.activates = false
  NSWorkspace.shared.open([project], withApplicationAt: bundle, configuration: config) { app, err in
    launched = app
    launchError = err
  }
}
let until = start.addingTimeInterval(35)
var ready: Date?
while Date() < until {
  RunLoop.current.run(until: Date().addingTimeInterval(0.15))
  if let launchError { fail("Launch Services could not open Studio: \(launchError)") }
  if fromCLI && launched == nil { launched = runningCopy() }
  if let app = launched {
    guard !app.isTerminated else { fail("The packaged Studio process exited during startup.") }
    if app.isFinishedLaunching && projectSeen() {
      if ready == nil { ready = Date() }
      if Date().timeIntervalSince(ready!) > 1 {
        let actual = app.bundleURL?.resolvingSymlinksInPath().standardizedFileURL
        guard actual == bundle.resolvingSymlinksInPath().standardizedFileURL else {
          fail("Launch Services opened another copy of Studio.")
        }
        let result: [String: Any] = [
          "status": "PASS", "bundle": bundle.path, "pid": app.processIdentifier,
          "launched_by": fromCLI ? "embedded CLI" : "Launch Services document event",
          "finished_launching": true, "finder_project_opened": true,
          "elapsed_seconds": Date().timeIntervalSince(start),
        ]
        let data = try! JSONSerialization.data(withJSONObject: result, options: [.sortedKeys])
        print(String(data: data, encoding: .utf8)!)
        _ = app.terminate()
        exit(0)
      }
    }
  }
}
_ = launched?.terminate()
FileHandle.standardError.write(
  Data(
    "The packaged Studio app did not acknowledge the project before the cold-launch timeout.\n".utf8
  ))
exit(1)
