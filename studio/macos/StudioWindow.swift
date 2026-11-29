import AppKit
import UniformTypeIdentifiers
import WebKit

struct StudioDialogs {
  var choose: (NSSavePanel, NSWindow, @escaping ([URL]?) -> Void) -> Void = { panel, window, reply in
    panel.beginSheetModal(for: window) { response in
      guard response == .OK else { return reply(nil) }
      if let open = panel as? NSOpenPanel { reply(open.urls) }
      else { reply(panel.url.map { [$0] }) }
    }
  }
  var confirm: (NSAlert) -> NSApplication.ModalResponse = { $0.runModal() }
}

final class StudioWindow: NSWindowController, NSWindowDelegate, WKNavigationDelegate, WKUIDelegate,
  WKScriptMessageHandlerWithReply
{
  let web: WKWebView
  let backend: StudioBackend
  private let dialogs: StudioDialogs
  private let entry: URL
  private var initial: URL?
  private let recentKey = "RecentProjects"
  var onClose: (() -> Void)?

  init(
    resources: URL, cache: URL, initial: URL?,
    configuration: WKWebViewConfiguration = WKWebViewConfiguration(), dialogs: StudioDialogs = StudioDialogs(),
    backend: StudioBackend? = nil
  ) {
    self.dialogs = dialogs
    self.initial = initial
    entry = resources.appendingPathComponent("Editor/index.html")
    self.backend = backend ?? Backend(resources: resources, cache: cache)
    configuration.mediaTypesRequiringUserActionForPlayback = []
    web = WKWebView(frame: .zero, configuration: configuration)
    let panel = NSWindow(
      contentRect: NSRect(x: 0, y: 0, width: 1290, height: 818),
      styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false
    )
    super.init(window: panel)
    panel.delegate = self
    panel.title = "PixelRonin Studio"
    panel.minSize = NSSize(width: 780, height: 560)
    panel.appearance = NSAppearance(named: .darkAqua)
    panel.backgroundColor = NSColor(calibratedWhite: 0.08, alpha: 1)
    if let content = panel.contentView {
      web.frame = content.bounds
      web.autoresizingMask = [.width, .height]
      content.addSubview(web)
    }
    panel.initialFirstResponder = web
    panel.tabbingMode = .disallowed
    panel.isReleasedWhenClosed = false
    panel.center()
    panel.setFrameAutosaveName("PixelRonin Studio")
    web.navigationDelegate = self
    web.uiDelegate = self
    web.configuration.userContentController.addScriptMessageHandler(
      self, contentWorld: .page, name: "studio")
    web.loadFileURL(entry, allowingReadAccessTo: entry.deletingLastPathComponent())
  }
  required init?(coder: NSCoder) { fatalError("Studio windows are created programmatically.") }

  func performEditorCommand(_ name: String) {
    web.callAsyncJavaScript(
      "return await window.pixelroninCommand?.(command)", arguments: ["command": name],
      in: nil, in: .page, completionHandler: nil)
  }
  private var recent: [String] {
    (UserDefaults.standard.stringArray(forKey: recentKey) ?? []).filter {
      FileManager.default.fileExists(atPath: $0)
    }
  }
  private func remember(_ path: String) {
    var paths = recent.filter { $0 != path }
    paths.insert(path, at: 0)
    UserDefaults.standard.set(Array(paths.prefix(12)), forKey: recentKey)
    NSDocumentController.shared.noteNewRecentDocumentURL(URL(fileURLWithPath: path))
  }
  private func ask(
    _ message: [String: Any], opened: Bool = false, _ reply: @escaping (Any?, String?) -> Void
  ) {
    backend.request(message) { [weak self] result in
      switch result {
      case .success(let value):
        if opened, let item = value as? [String: Any], let path = item["path"] as? String {
          self?.remember(path)
          self?.window?.representedURL = URL(fileURLWithPath: path)
        }
        reply(value, nil)
      case .failure(let error): reply(nil, error.localizedDescription)
      }
    }
  }
  private func selectOpen(_ reply: @escaping (Any?, String?) -> Void) {
    guard let window else { return reply(nil, "Window closed.") }
    let panel = NSOpenPanel()
    panel.title = "Open a PixelRonin project"
    panel.prompt = "Open Project"
    panel.canChooseFiles = true
    panel.canChooseDirectories = true
    panel.allowsMultipleSelection = false
    panel.allowedContentTypes = [UTType(filenameExtension: "wdoc") ?? .data]
    dialogs.choose(panel, window) { urls in
      guard let url = urls?.first else { return reply(NSNull(), nil) }
      self.ask(["method": "open", "path": url.path], opened: true, reply)
    }
  }
  private func selectSave(
    _ method: String, message: [String: Any], reply: @escaping (Any?, String?) -> Void
  ) {
    guard let window else { return reply(nil, "Window closed.") }
    let copying = method == "chooseCopy"
    let panel = NSSavePanel()
    panel.title = copying ? "Save a project copy" : "Create a PixelRonin project"
    panel.prompt = copying ? "Save Copy" : "Create Project"
    panel.canCreateDirectories = true
    panel.allowedContentTypes = [UTType(filenameExtension: "wdoc") ?? .data]
    panel.nameFieldStringValue = copying ? "Game copy.wdoc" : "My game.wdoc"
    let starter = NSPopUpButton(frame: .zero, pullsDown: false)
    if !copying {
      starter.addItems(withTitles: ["Ronin Dodge", "Caravan Pass"])
      starter.setAccessibilityLabel("Starter project")
      let choices = NSStackView(views: [NSTextField(labelWithString: "Starter project"), starter])
      choices.orientation = .horizontal
      choices.spacing = 10
      choices.setFrameSize(choices.fittingSize)
      panel.accessoryView = choices
    }
    dialogs.choose(panel, window) { urls in
      guard let url = urls?.first else { return reply(NSNull(), nil) }
      var request: [String: Any] = ["method": copying ? "copy" : "create", "path": url.path]
      if copying {
        request["changes"] = message["changes"] ?? [:]
      } else {
        request["template"] = starter.indexOfSelectedItem == 1 ? "caravan-pass" : "ronin-dodge"
      }
      self.ask(request, opened: true, reply)
    }
  }

  func userContentController(
    _ controller: WKUserContentController, didReceive message: WKScriptMessage,
    replyHandler: @escaping (Any?, String?) -> Void
  ) {
    guard message.frameInfo.isMainFrame, message.webView === web,
      web.url?.standardizedFileURL == entry.standardizedFileURL,
      let request = message.body as? [String: Any], let method = request["method"] as? String
    else {
      return replyHandler(nil, "This request must come from the Studio window.")
    }
    switch method {
    case "boot":
      if let url = initial {
        initial = nil
        ask(["method": "open", "path": url.path], opened: true, replyHandler)
      } else {
        replyHandler(NSNull(), nil)
      }
    case "recent": replyHandler(recent, nil)
    case "openRecent":
      guard let path = request["path"] as? String, recent.contains(path) else {
        return replyHandler(nil, "This project is no longer in the recent list.")
      }
      ask(["method": "open", "path": path], opened: true, replyHandler)
    case "chooseOpen": selectOpen(replyHandler)
    case "chooseNew", "chooseCopy": selectSave(method, message: request, reply: replyHandler)
    case "edited":
      window?.isDocumentEdited = request["dirty"] as? Bool == true
      if let title = request["title"] as? String { window?.title = title + " — PixelRonin Studio" }
      replyHandler(true, nil)
    case "read", "save", "reload", "build", "lastBuild", "manual", "page", "search",
      "scoreDefaults", "spriteOp", "audioLibrary", "audioPreview", "midiInfo", "midiSong":
      ask(request, replyHandler)
    default: replyHandler(nil, "Unknown Studio command.")
    }
  }

  func reviewChanges(_ completion: @escaping (Bool) -> Void) {
    guard window?.isDocumentEdited == true else { return completion(true) }
    let prompt = NSAlert()
    prompt.messageText = "Save your project before closing?"
    prompt.informativeText = "Your recent edits are still in this window."
    prompt.addButton(withTitle: "Save")
    prompt.addButton(withTitle: "Cancel")
    prompt.addButton(withTitle: "Discard Changes")
    switch dialogs.confirm(prompt) {
    case .alertFirstButtonReturn:
      web.callAsyncJavaScript(
        "return await window.pixelroninCommand('save')", arguments: [:], in: nil, in: .page
      ) { result in
        switch result {
        case .success(let clean): completion(clean as? Bool == true)
        case .failure: completion(false)
        }
      }
    case .alertThirdButtonReturn: completion(true)
    default: completion(false)
    }
  }
  func windowShouldClose(_ sender: NSWindow) -> Bool {
    if !sender.isDocumentEdited { return true }
    reviewChanges { allow in
      if allow { DispatchQueue.main.async { sender.close() } }
    }
    return false
  }
  func windowWillClose(_ notification: Notification) {
    web.configuration.userContentController.removeScriptMessageHandler(
      forName: "studio", contentWorld: .page)
    backend.close()
    onClose?()
  }
  func webView(
    _ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
    decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
  ) {
    guard let url = action.request.url else { return decisionHandler(.cancel) }
    if action.targetFrame?.isMainFrame == true
      && url.standardizedFileURL == entry.standardizedFileURL
    {
      return decisionHandler(.allow)
    }
    if action.targetFrame?.isMainFrame == false && url.scheme == "about" {
      return decisionHandler(.allow)
    }
    if action.navigationType == .linkActivated, ["https", "http"].contains(url.scheme ?? "") {
      NSWorkspace.shared.open(url)
    }
    decisionHandler(.cancel)
  }
  func webView(
    _ webView: WKWebView, runOpenPanelWith parameters: WKOpenPanelParameters,
    initiatedByFrame frame: WKFrameInfo,
    completionHandler: @escaping ([URL]?) -> Void
  ) {
    guard frame.isMainFrame, let window else { return completionHandler(nil) }
    webView.evaluateJavaScript("document.activeElement?.getAttribute('accept') || ''") { raw, _ in
      let accept = (raw as? String ?? "").lowercased()
      let midi = UTType(filenameExtension: "mid") ?? .data
      let panel = NSOpenPanel()
      if accept.contains("png") { panel.allowedContentTypes = [.png] }
      else if accept.contains("wav") { panel.allowedContentTypes = [.wav] }
      else if accept.contains("mid") { panel.allowedContentTypes = [midi] }
      else { panel.allowedContentTypes = [.png, .wav, midi] }
      panel.allowsMultipleSelection = parameters.allowsMultipleSelection
      self.dialogs.choose(panel, window, completionHandler)
    }
  }
}
