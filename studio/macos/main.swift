import AppKit

final class StudioApp: NSObject, NSApplicationDelegate {
  private var windows: [StudioWindow] = []
  private var reviewingQuit = false
  private var current: StudioWindow? {
    if let active = NSApp.keyWindow, let editor = windows.first(where: { $0.window === active }) {
      return editor
    }
    return windows.last
  }

  func applicationDidFinishLaunching(_ notification: Notification) {
    NSApp.setActivationPolicy(.regular)
    makeMenu()
    DispatchQueue.main.async {
      if self.windows.isEmpty { self.open(nil) }
      NSApp.activate(ignoringOtherApps: true)
    }
  }

  func application(_ application: NSApplication, open urls: [URL]) { for url in urls { open(url) } }
  func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool
  {
    if !flag { open(nil) }
    return true
  }
  func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
    !reviewingQuit
  }

  func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
    if reviewingQuit { return .terminateLater }
    guard windows.contains(where: { $0.window?.isDocumentEdited == true }) else {
      return .terminateNow
    }
    reviewingQuit = true
    DispatchQueue.main.async { self.reviewNextWindow() }
    return .terminateLater
  }

  private func reviewNextWindow() {
    guard let editor = windows.first(where: { $0.window?.isDocumentEdited == true }) else {
      reviewingQuit = false
      NSApp.reply(toApplicationShouldTerminate: true)
      return
    }
    editor.window?.makeKeyAndOrderFront(nil)
    editor.reviewChanges { accepted in
      if accepted {
        editor.window?.close()
        DispatchQueue.main.async { self.reviewNextWindow() }
      } else {
        self.reviewingQuit = false
        NSApp.reply(toApplicationShouldTerminate: false)
      }
    }
  }

  private func open(_ url: URL?) {
    if let url,
      let existing = windows.first(where: {
        $0.window?.representedURL?.standardizedFileURL == url.standardizedFileURL
      })
    {
      existing.showWindow(nil)
      return
    }
    guard let resources = Bundle.main.resourceURL else { return }
    let cache = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
      .appendingPathComponent("org.pixelronin.studio/Projects", isDirectory: true)
    let controller = StudioWindow(resources: resources, cache: cache, initial: url)
    windows.append(controller)
    controller.onClose = { [weak self, weak controller] in
      self?.windows.removeAll { $0 === controller }
    }
    controller.showWindow(nil)
    controller.window?.makeKeyAndOrderFront(nil)
  }

  @objc private func editorAction(_ item: NSMenuItem) {
    if windows.isEmpty { open(nil) }
    if let action = item.representedObject as? String { current?.performEditorCommand(action) }
  }
  private func makeMenu() {
    let bar = NSMenu()
    NSApp.mainMenu = bar
    func menu(_ name: String) -> NSMenu {
      let item = NSMenuItem()
      bar.addItem(item)
      let result = NSMenu(title: name)
      item.submenu = result
      return result
    }
    func action(
      _ menu: NSMenu, _ title: String, _ id: String, _ key: String = "",
      _ mask: NSEvent.ModifierFlags = [.command]
    ) {
      let item = menu.addItem(
        withTitle: title, action: #selector(editorAction(_:)), keyEquivalent: key)
      item.target = self
      item.representedObject = id
      item.keyEquivalentModifierMask = mask
    }
    let app = menu("PixelRonin Studio")
    app.addItem(
      withTitle: "About PixelRonin Studio",
      action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)), keyEquivalent: "")
    app.addItem(.separator())
    app.addItem(
      withTitle: "Hide PixelRonin Studio", action: #selector(NSApplication.hide(_:)),
      keyEquivalent: "h")
    app.addItem(
      withTitle: "Quit PixelRonin Studio", action: #selector(NSApplication.terminate(_:)),
      keyEquivalent: "q")
    let file = menu("File")
    action(file, "New Project…", "new", "n")
    action(file, "Open Project…", "open", "o")
    action(file, "New Source File…", "newSource", "n", [.command, .option])
    file.addItem(.separator())
    action(file, "Save Project", "save", "s")
    action(file, "Save a Copy…", "copy", "s", [.command, .shift])
    action(file, "Reload Project", "reload")
    file.addItem(.separator())
    file.addItem(
      withTitle: "Close Window", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
    let edit = menu("Edit")
    action(edit, "Undo", "undo", "z")
    action(edit, "Redo", "redo", "z", [.command, .shift])
    edit.addItem(.separator())
    for (title, selector, key) in [
      ("Cut", "cut:", "x"), ("Copy", "copy:", "c"), ("Paste", "paste:", "v"),
      ("Select All", "selectAll:", "a"),
    ] {
      edit.addItem(withTitle: title, action: NSSelectorFromString(selector), keyEquivalent: key)
    }
    action(edit, "Find in File", "find", "f")
    let view = menu("View")
    for (name, command, key) in [
      ("Code", "code", "1"), ("Sprites", "sprites", "2"), ("Audio", "audio", "3"),
      ("Game", "game", "4"),
    ] {
      action(view, name, command, key)
    }
    let run = menu("Run")
    action(run, "Build and Play", "play", "\r")
    action(run, "Show Game", "preview")
    let help = menu("Help")
    action(help, "Search the Manual", "docs", "k")
    NSApp.helpMenu = help
  }
}

let application = NSApplication.shared
let delegate = StudioApp()
application.delegate = delegate
application.run()
