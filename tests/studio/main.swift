import AppKit
import WebKit

// Run the production window and SDK bridge with a reserved test project.
// The probe and its message handler exist in this test executable only.
final class Probe: NSObject, WKScriptMessageHandler {
  var window: StudioWindow!
  let output: URL
  let start = Date()
  let limit: TimeInterval
  private var finished = false
  init(output: URL, limit: TimeInterval) {
    self.output = output
    self.limit = limit
  }

  func log(_ message: String) { FileHandle.standardError.write(Data((message + "\n").utf8)) }
  func finish(_ result: [String: Any], success: Bool) {
    guard !finished else { return }
    finished = true
    var report = result
    report["elapsed_seconds"] = Date().timeIntervalSince(start)
    report["status"] = success ? "PASS" : "FAIL"
    report["start_utc"] = ISO8601DateFormatter().string(from: start)
    report["end_utc"] = ISO8601DateFormatter().string(from: Date())
    let data = try! JSONSerialization.data(
      withJSONObject: report, options: [.prettyPrinted, .sortedKeys])
    try! data.write(to: output.appendingPathComponent("native.json"), options: .atomic)
    window.backend.close()
    log("Studio native probe " + (success ? "passed" : "failed") + " · " + output.path)
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { exit(success ? 0 : 1) }
  }
  func userContentController(
    _ controller: WKUserContentController, didReceive message: WKScriptMessage
  ) {
    guard message.frameInfo.isMainFrame, let data = message.body as? [String: Any],
      let event = data["event"] as? String
    else { return }
    switch event {
    case "pass", "fail": finish(data, success: event == "pass")
    case "log": log(data["message"] as? String ?? "")
    case "observation":
      guard let nativeWindow = window.window else { return }
      var record = data
      record["utc"] = ISO8601DateFormatter().string(from: Date())
      record["window_visible"] = nativeWindow.isVisible
      record["window_on_screen"] = nativeWindow.occlusionState.contains(.visible)
      record["minimized"] = nativeWindow.isMiniaturized
      let file = output.appendingPathComponent("observations.jsonl")
      if !FileManager.default.fileExists(atPath: file.path) {
        FileManager.default.createFile(atPath: file.path, contents: nil)
      }
      if let handle = try? FileHandle(forWritingTo: file) {
        defer { try? handle.close() }
        _ = try? handle.seekToEnd()
        if var row = try? JSONSerialization.data(withJSONObject: record, options: [.sortedKeys]) {
          row.append(10)
          try? handle.write(contentsOf: row)
        }
      }
    case "documentEdited":
      let edited = window.window?.isDocumentEdited == true
      window.web.evaluateJavaScript(
        "window.dispatchEvent(new CustomEvent('studio-probe-edited', { detail: \(edited) }))")
    case "hideWindow": window.window?.orderOut(nil)
    case "resumeWindow":
      guard let nativeWindow = window.window else { return }
      NSApp.unhideWithoutActivation()
      if nativeWindow.isMiniaturized { nativeWindow.deminiaturize(nil) }
      nativeWindow.orderFrontRegardless()
    case "windowCycle":
      guard let nativeWindow = window.window else { return }
      nativeWindow.miniaturize(nil)
      DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) {
        nativeWindow.deminiaturize(nil)
        nativeWindow.makeKeyAndOrderFront(nil)
        self.window.web.evaluateJavaScript(
          "window.dispatchEvent(new Event('studio-probe-restored'))")
      }
    case "snapshot":
      guard let name = data["name"] as? String,
        ["code", "sprites", "audio", "manual", "game", "error", "music-library", "effect-library"].contains(name)
      else { return }
      window.web.takeSnapshot(with: nil) { image, _ in
        if let bytes = image?.tiffRepresentation, let bitmap = NSBitmapImageRep(data: bytes),
          let png = bitmap.representation(using: .png, properties: [:])
        {
          try? png.write(to: self.output.appendingPathComponent(name + ".png"), options: .atomic)
        }
      }
    default: break
    }
  }
  func watchdog() {
    guard !finished else { return }
    if Date().timeIntervalSince(start) > limit {
      window.web.evaluateJavaScript(
        "JSON.stringify({url:location.href,visibility:document.visibilityState,status:document.getElementById('status')?.textContent,error:document.getElementById('error-detail')?.textContent,body:document.body?.innerText.slice(0,1000)})"
      ) { value, error in
        let session = CGSessionCopyCurrentDictionary() as? [String: Any]
        self.finish(
          [
            "error": "Native probe timed out",
            "screen_locked": session?["CGSSessionScreenIsLocked"] as? Bool ?? false,
            "display_asleep": CGDisplayIsAsleep(CGMainDisplayID()) != 0,
            "window": value as? String ?? error?.localizedDescription ?? "",
          ], success: false)
      }
    } else {
      DispatchQueue.main.asyncAfter(deadline: .now() + 3) { self.watchdog() }
    }
  }
}

let args = CommandLine.arguments
guard args.count == 6, let minutes = Double(args[5]), minutes >= 0 && minutes <= 180 else {
  fatalError("studio-probe APP_RESOURCES TEST_PROJECT TEST_JS OUTPUT_DIRECTORY ENDURANCE_MINUTES")
}
let resources = URL(fileURLWithPath: args[1]).standardizedFileURL
let project = URL(fileURLWithPath: args[2]).standardizedFileURL
let script = try! String(contentsOfFile: args[3], encoding: .utf8)
let output = URL(fileURLWithPath: args[4]).standardizedFileURL
try! FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let probe = Probe(output: output, limit: minutes * 60 + 110)
let configuration = WKWebViewConfiguration()
configuration.websiteDataStore = .nonPersistent()
configuration.userContentController.add(probe, name: "probe")
configuration.userContentController.addUserScript(
  WKUserScript(
    source: "window.probeMacWindow = true; window.probeMinutes = \(minutes);\n" + script,
    injectionTime: .atDocumentStart,
    forMainFrameOnly: false))
let controller = StudioWindow(
  resources: resources, cache: output.appendingPathComponent("Cache"), initial: project,
  configuration: configuration)
probe.window = controller
controller.window?.subtitle = "Temporary validation project"
controller.window?.setFrame(NSRect(x: 30, y: 50, width: 1250, height: 800), display: true)
controller.showWindow(nil)
controller.window?.orderFrontRegardless()
DispatchQueue.main.asyncAfter(deadline: .now() + 3) { probe.watchdog() }
app.run()
