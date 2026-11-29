import { spawn } from "node:child_process";
import readline from "node:readline";

// Only the native file selection and message transport are substituted. This is the app's
// actual SDK executable. Every project operation, documentation lookup, ROM and player is real.
export function studioBackend(cli, cache, env) {
  const proc = spawn(cli, ["studio-bridge", "--cache", cache], {
    env,
    stdio: ["pipe", "pipe", "inherit"],
  });
  const pending = [];
  const lines = readline.createInterface({ input: proc.stdout });
  lines.on("line", (line) => {
    const next = pending.shift();
    if (!next) throw Error("Unexpected SDK reply");
    const reply = JSON.parse(line);
    if (reply.ok) next.resolve(reply.data);
    else next.reject(Error(reply.error));
  });
  proc.on("exit", (code) => {
    for (const p of pending.splice(0)) p.reject(Error("SDK closed · " + code));
  });
  return {
    request(payload) {
      return new Promise((resolve, reject) => {
        pending.push({ resolve, reject });
        proc.stdin.write(JSON.stringify(payload) + "\n");
      });
    },
    stop() {
      proc.stdin.end();
    },
  };
}
