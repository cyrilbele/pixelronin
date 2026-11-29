import Darwin
import Foundation

// Only processes launched by this probe are eligible for the interruption test.
func stopChild() async throws {
  let list = Process()
  list.executableURL = URL(fileURLWithPath: "/usr/bin/pgrep")
  list.arguments = ["-P", String(getpid()), "-x", "pixelronin"]
  let pipe = Pipe()
  list.standardOutput = pipe
  try list.run()
  let result = pipe.fileHandleForReading.readDataToEndOfFile()
  list.waitUntilExit()
  let pids = String(decoding: result, as: UTF8.self).split(whereSeparator: { $0.isWhitespace })
    .compactMap { Int32($0) }
  guard list.terminationStatus == 0, pids.count == 1, kill(pids[0], SIGTERM) == 0 else {
    throw StudioFailure("Expected exactly one SDK child of the test process.")
  }
  for _ in 0..<100 {
    if kill(pids[0], 0) == -1 && errno == ESRCH { return }
    try await Task.sleep(nanoseconds: 20_000_000)
  }
  throw StudioFailure("The test SDK did not terminate.")
}

func ask(_ backend: Backend, _ request: [String: Any]) async throws -> Any {
  try await withCheckedThrowingContinuation { continuation in
    backend.request(request) { continuation.resume(with: $0) }
  }
}

func info(_ backend: Backend, _ request: [String: Any]) async throws -> [String: Any] {
  guard let value = try await ask(backend, request) as? [String: Any] else {
    throw StudioFailure("Expected project information.")
  }
  return value
}

@main
struct ReconnectCheck {
  static func check(_ resources: URL) async throws {
    let fm = FileManager.default
    let temporary = fm.temporaryDirectory.appendingPathComponent(
      "studio-reconnect-" + UUID().uuidString)
    try fm.createDirectory(at: temporary, withIntermediateDirectories: false)
    defer { try? fm.removeItem(at: temporary) }
    let document = temporary.appendingPathComponent("Recovery.wdoc")
    let cache = temporary.appendingPathComponent("Cache")
    let editor = Backend(resources: resources, cache: cache)
    let other = Backend(resources: resources, cache: cache)
    defer {
      editor.close()
      other.close()
    }
    let opened = try await info(editor, ["method": "create", "path": document.path])
    guard let version = opened["version"] as? String else {
      throw StudioFailure("Missing initial version.")
    }
    let draft = Data("int recovered(void) { return 42; }\n".utf8).base64EncodedString()
    try await stopChild()
    guard let pages = try await ask(editor, ["method": "manual"]) as? [[String: Any]],
      !pages.isEmpty
    else {
      throw StudioFailure("Could not read the manual after reconnecting.")
    }
    let saved = try await info(
      editor, ["method": "save", "changes": ["src/recovered.c": draft], "version": version])
    _ = try await info(editor, ["method": "reload"])
    let read = try await info(editor, ["method": "read", "path": "src/recovered.c"])
    guard read["content"] as? String == draft, let originalVersion = saved["version"] as? String
    else {
      throw StudioFailure("The recovered draft did not reach the WDoc.")
    }
    try await stopChild()
    let outside = try await info(other, ["method": "open", "path": document.path])
    guard let externalVersion = outside["version"] as? String else {
      throw StudioFailure("Missing second version.")
    }
    let neighbor = Data("int neighbor(void) { return 12; }\n".utf8).base64EncodedString()
    _ = try await info(
      other,
      ["method": "save", "version": externalVersion, "changes": ["src/neighbor.c": neighbor]])
    do {
      _ = try await info(
        editor,
        ["method": "save", "version": originalVersion, "changes": ["src/recovered.c": neighbor]])
      throw StudioFailure("A stale save overwrote a changed project.")
    } catch let e as StudioFailure where e.message.contains("changed on disk") {
      let copy = temporary.appendingPathComponent("Saved draft.wdoc")
      _ = try await info(
        editor, ["method": "copy", "path": copy.path, "changes": ["src/recovered.c": neighbor]])
      let copied = try await info(editor, ["method": "read", "path": "src/recovered.c"])
      let stillOnDisk = try await info(other, ["method": "read", "path": "src/recovered.c"])
      guard copied["content"] as? String == neighbor, stillOnDisk["content"] as? String == draft
      else {
        throw StudioFailure("The conflict copy or original source was incorrect.")
      }
    }
  }

  static func main() async {
    guard CommandLine.arguments.count == 2 else { exit(2) }
    do {
      try await check(URL(fileURLWithPath: CommandLine.arguments[1]))
      print(
        "{\"status\":\"PASS\",\"sdk_restarts\":2,\"draft_persisted\":true,\"conflict_copy\":true}")
    } catch {
      FileHandle.standardError.write(Data((error.localizedDescription + "\n").utf8))
      exit(1)
    }
  }
}
