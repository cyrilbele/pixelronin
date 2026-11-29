import AppKit
import WebKit

final class RecordingSDK: StudioBackend {
  var closed = false
  var project: String?
  func request(_ message: [String: Any], completion: @escaping (Result<Any, Error>) -> Void) {
    switch message["method"] as? String {
    case "open", "create", "copy":
      project = message["path"] as? String
      completion(.success(message))
    case "read":
      if project != nil {
        completion(.success(["content": "YQ=="]))
      } else {
        completion(.failure(StudioFailure("Open a project first.")))
      }
    default: completion(.failure(StudioFailure("Unexpected SDK call.")))
    }
  }
  func close() { closed = true }
}

/// Exercise the native window adapter with an inert HTML document, a recording SDK and scripted choices.
@main
@MainActor
struct WindowTests {
  static func wait(_ condition: () -> Bool) throws {
    let limit = Date(timeIntervalSinceNow: 10)
    while !condition() {
      guard Date() < limit else { throw StudioFailure("Timed out waiting for the fixture page") }
      RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.005))
    }
  }
  static func js(_ window: StudioWindow, _ body: String, _ arguments: [String: Any] = [:]) throws
    -> Any?
  {
    var result: Result<Any, Error>?
    window.web.callAsyncJavaScript(body, arguments: arguments, in: nil, in: .page) { result = $0 }
    try wait { result != nil }
    return try result!.get()
  }
  static func main() throws {
    let app = NSApplication.shared
    app.setActivationPolicy(.prohibited)
    let resources = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
    let editor = resources.appendingPathComponent("Editor", isDirectory: true)
    try FileManager.default.createDirectory(at: editor, withIntermediateDirectories: true)
    let entry = editor.appendingPathComponent("index.html")
    try """
    <!doctype html><title>Native unit fixture</title><script>
    window.commands=[]; window.clean=true;
    window.pixelroninCommand=async command=>{commands.push(command);return clean;};
    </script>
    """.write(to: entry, atomically: true, encoding: .utf8)
    let original = resources.appendingPathComponent("First.wdoc")
    let other = resources.appendingPathComponent("Second.wdoc")
    for file in [original, other] { try Data().write(to: file) }
    var choice: [URL]? = [other]
    var answer = NSApplication.ModalResponse.alertSecondButtonReturn
    var panelName = ""
    var dialogs = StudioDialogs()
    dialogs.choose = { panel, _, finish in
      panelName = panel.prompt ?? ""
      if let view = panel.accessoryView as? NSStackView,
        let starter = view.arrangedSubviews.last as? NSPopUpButton
      {
        starter.selectItem(at: 1)
      }
      finish(choice)
    }
    dialogs.confirm = { alert in
      precondition(alert.buttons.map(\.title) == ["Save", "Cancel", "Discard Changes"])
      return answer
    }
    let configuration = WKWebViewConfiguration()
    configuration.websiteDataStore = .nonPersistent()
    let sdk = RecordingSDK()
    let window = StudioWindow(
      resources: resources, cache: resources.appendingPathComponent("cache"),
      initial: original, configuration: configuration, dialogs: dialogs, backend: sdk)
    try wait { window.web.url == entry && !window.web.isLoading }
    func ask(_ method: String, _ fields: [String: Any] = [:]) throws -> Any? {
      var request = fields
      request["method"] = method
      return try js(
        window, "return await webkit.messageHandlers.studio.postMessage(msg)", ["msg": request])
    }
    let boot = try ask("boot") as? [String: Any]
    precondition(boot?["path"] as? String == original.path)
    let secondBoot = try ask("boot")
    precondition(secondBoot is NSNull || secondBoot == nil)
    let recent = try ask("recent") as? [String]
    precondition(recent?.first == original.path && window.window?.representedURL == original)
    do {
      _ = try ask("openRecent", ["path": "/unknown"])
      fatalError("Accepted an unknown recent project")
    } catch {}
    _ = try ask("openRecent", ["path": original.path])
    _ = try ask("read")
    _ = try ask("edited", ["dirty": true, "title": "Fixture"])
    precondition(window.window!.isDocumentEdited && window.window!.title.contains("Fixture"))
    let opened = try ask("chooseOpen") as? [String: Any]
    precondition(panelName == "Open Project" && opened?["path"] as? String == other.path)
    let created = try ask("chooseNew") as? [String: Any]
    precondition(panelName == "Create Project" && created?["template"] as? String == "caravan-pass")
    let copy = try ask("chooseCopy", ["changes": ["src/main.c": "YQ=="]]) as? [String: Any]
    precondition(
      panelName == "Save Copy" && (copy?["changes"] as? [String: String])?["src/main.c"] == "YQ==")
    choice = nil
    let cancelled = try ask("chooseOpen")
    precondition(cancelled is NSNull || cancelled == nil)
    do {
      _ = try ask("unknown")
      fatalError("Unexpected command accepted")
    } catch {}
    window.performEditorCommand("docs")
    let received = try js(window, "return commands.includes('docs')") as? Bool
    precondition(received == true)
    func mayClose() throws -> Bool {
      var allow: Bool?
      window.reviewChanges { allow = $0 }
      try wait { allow != nil }
      return allow!
    }
    let cancelledClose = try mayClose()
    precondition(!cancelledClose)
    precondition(!window.windowShouldClose(window.window!))
    answer = .alertThirdButtonReturn
    let discard = try mayClose()
    precondition(discard)
    answer = .alertFirstButtonReturn
    let save = try mayClose()
    precondition(save)
    _ = try js(window, "window.clean=false;return true")
    let newerEdits = try mayClose()
    precondition(!newerEdits)
    _ = try ask("edited", ["dirty": false])
    precondition(window.windowShouldClose(window.window!))
    let clean = try mayClose()
    precondition(clean)
    let delegate = StudioApp()
    delegate.makeMenu()
    delegate.track(window)
    let menus = app.mainMenu!.items.compactMap(\.submenu)
    let play = menus.first { $0.title == "Run" }!.item(withTitle: "Build and Play")!
    precondition(play.representedObject as? String == "play" && play.keyEquivalent == "\r")
    let manual = app.helpMenu!.item(withTitle: "Search the Manual")!
    precondition(manual.representedObject as? String == "docs" && manual.keyEquivalent == "k")
    precondition(delegate.applicationShouldHandleReopen(app, hasVisibleWindows: true))
    precondition(delegate.applicationShouldTerminateAfterLastWindowClosed(app))
    precondition(delegate.applicationShouldTerminate(app) == .terminateNow)
    let sent = app.sendAction(play.action!, to: play.target, from: play)
    let routed = try js(window, "return commands.at(-1)") as? String
    precondition(sent && routed == "play")
    var closed = false
    let onClose = window.onClose
    window.onClose = {
      closed = true
      onClose?()
    }
    window.window!.close()
    precondition(closed && sdk.closed)
    print("PASS Native menu commands, document routing and unsaved changes")
  }
}
