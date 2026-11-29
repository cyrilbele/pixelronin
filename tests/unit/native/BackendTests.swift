import Foundation

@main
struct BackendTests {
  static func request(_ backend: Backend, _ method: String, _ fields: [String: Any] = [:]) throws
    -> Any
  {
    var result: Result<Any, Error>?
    var message = fields
    message["method"] = method
    backend.request(message) { result = $0 }
    let limit = Date(timeIntervalSinceNow: 8)
    while result == nil && Date() < limit {
      RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.005))
    }
    guard let result else { throw StudioFailure("Request timed out: \(method)") }
    return try result.get()
  }

  static func main() throws {
    let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
    let backend = Backend(resources: directory, cache: directory.appendingPathComponent("cache"))
    let paths = try request(backend, "environment") as! [String: String]
    precondition(paths["tools"] == directory.appendingPathComponent("SDK/toolchain").path)
    precondition(paths["cache"] == directory.appendingPathComponent("cache").path)
    let opened = try request(backend, "open", ["path": "/fixture/game.wdoc"]) as! [String: String]
    precondition(opened["path"] == "/fixture/game.wdoc")
    for (method, reason) in [
      ("malformed", "Invalid response"), ("error", "invalid request"), ("end", "Your edits"),
    ] {
      do {
        _ = try request(backend, method)
        fatalError("Expected \(method) to fail")
      } catch {
        precondition(error.localizedDescription.contains(reason), error.localizedDescription)
      }
    }
    // The first request after a lost pipe may come from the sprite editor.
    let sprite = try request(backend, "spriteOp") as! [String: String]
    precondition(sprite["path"] == opened["path"] && sprite["method"] == "spriteOp")
    let empty = try request(backend, "missing")
    precondition(empty is NSNull)
    backend.close()
    print("PASS Native SDK transport and project recovery")
  }
}
