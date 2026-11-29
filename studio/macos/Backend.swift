import Darwin
import Foundation

struct StudioFailure: LocalizedError {
  let message: String
  init(_ message: String) { self.message = message }
  var errorDescription: String? { message }
}

protocol StudioBackend {
  func request(_ message: [String: Any], completion: @escaping (Result<Any, Error>) -> Void)
  func close()
}

/// A window owns one SDK process. The serial queue preserves request order and
/// keeps compilation and pipe I/O off the application thread.
final class Backend: StudioBackend {
  private let queue = DispatchQueue(label: "org.pixelronin.studio.sdk", qos: .userInitiated)
  private let executable: URL
  private let cache: URL
  private var process: Process?
  private var input: FileHandle?
  private var output: FileHandle?
  private var projectPath: String?
  private var projectLoaded = false

  init(resources: URL, cache: URL) {
    executable = resources.appendingPathComponent("SDK/bin/pixelronin")
    self.cache = cache
  }

  private func start() throws {
    if process?.isRunning == true { return }
    disconnect()
    let child = Process()
    child.executableURL = executable
    child.arguments = ["studio-bridge", "--cache", cache.path]
    // The standalone app always uses its own arm64 cross-compiler.
    var environment = ProcessInfo.processInfo.environment
    environment["PIXELRONIN_TOOLCHAIN"] =
      executable.deletingLastPathComponent()
      .deletingLastPathComponent().appendingPathComponent("toolchain").path
    child.environment = environment
    let incoming = Pipe()
    let outgoing = Pipe()
    child.standardInput = incoming
    child.standardOutput = outgoing
    child.standardError = FileHandle.standardError
    try child.run()
    process = child
    input = incoming.fileHandleForWriting
    output = outgoing.fileHandleForReading
    // A terminated compiler must not deliver SIGPIPE to the editor window.
    if fcntl(incoming.fileHandleForWriting.fileDescriptor, F_SETNOSIGPIPE, 1) == -1 {
      disconnect()
      throw StudioFailure("Could not configure the SDK connection.")
    }
  }

  private func disconnect() {
    try? input?.close()
    try? output?.close()
    if let child = process, child.isRunning { child.terminate() }
    input = nil
    output = nil
    process = nil
    projectLoaded = false
  }

  private func response(to request: Data) throws -> Data {
    guard let input, let output else { throw StudioFailure("The SDK connection is closed.") }
    try input.write(contentsOf: request)
    var buffer = Data()
    var chunk = [UInt8](repeating: 0, count: 65_536)
    while true {
      let count = Darwin.read(output.fileDescriptor, &chunk, chunk.count)
      if count < 0 && errno == EINTR { continue }
      guard count > 0 else { throw StudioFailure("The SDK process stopped.") }
      buffer.append(contentsOf: chunk.prefix(count))
      guard buffer.count <= 64 * 1024 * 1024 else {
        throw StudioFailure("SDK response exceeds the Studio limit.")
      }
      if buffer.last == 10 { return buffer }
    }
  }

  private func send(_ message: [String: Any]) throws -> Any {
    var request = try JSONSerialization.data(withJSONObject: message)
    guard request.count < 48 * 1024 * 1024 else {
      throw StudioFailure("These edits exceed the WDoc message limit.")
    }
    request.append(10)
    let record: Data
    do { record = try response(to: request) } catch {
      disconnect()
      throw StudioFailure(
        "\(error.localizedDescription) Your edits are still in this window. Try the action again.")
    }
    guard let reply = try JSONSerialization.jsonObject(with: record) as? [String: Any] else {
      throw StudioFailure("Invalid response from the SDK.")
    }
    guard reply["ok"] as? Bool == true else {
      throw StudioFailure(reply["error"] as? String ?? "The SDK could not complete the action.")
    }
    return reply["data"] ?? NSNull()
  }

  private func exchange(_ message: [String: Any]) throws -> Any {
    try start()
    let method = message["method"] as? String ?? ""
    if !projectLoaded, let projectPath,
      ["read", "save", "copy", "reload", "build", "lastBuild", "spriteOp", "audioLibrary", "audioPreview", "midiSong"].contains(method)
    {
      _ = try send(["method": "open", "path": projectPath])
      projectLoaded = true
    }
    let result = try send(message)
    if ["open", "create", "copy"].contains(method),
      let info = result as? [String: Any], let path = info["path"] as? String
    {
      projectPath = path
      projectLoaded = true
    }
    return result
  }

  func request(_ message: [String: Any], completion: @escaping (Result<Any, Error>) -> Void) {
    queue.async {
      let result = Result { try self.exchange(message) }
      DispatchQueue.main.async { completion(result) }
    }
  }

  func close() {
    queue.async {
      self.disconnect()
      self.projectPath = nil
    }
  }
}
