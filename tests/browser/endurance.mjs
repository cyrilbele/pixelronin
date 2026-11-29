// Real-time replay through the shipped Canvas and WebAudio pipeline.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";
import { chromium, webkit } from "playwright-core";

const [html, replay, cli, cart, count, folder, engine = "chromium"] =
  process.argv.slice(2);
const engines = { chromium, webkit };
const target = Number(count);
if (
  !folder ||
  !Object.hasOwn(engines, engine) ||
  !Number.isSafeInteger(target) ||
  target < 100 ||
  target > 1000000
)
  throw Error(
    "node endurance.mjs player.html replay.json pixelronin cart.zip FRAMES results-folder [chromium|webkit]",
  );
await fs.mkdir(folder, { recursive: true });
const browser = await engines[engine].launch({
  headless: true,
  ...(engine === "chromium" && process.env.PIXELRONIN_CHROME
    ? { executablePath: process.env.PIXELRONIN_CHROME }
    : {}),
});
try {
  // WebKit's network switch also affects local file I/O. Block external URLs from the start,
  // then switch WebKit offline once the HTML and the user's local replay are loaded.
  const context = await browser.newContext({ offline: engine === "chromium" });
  await context.route(/^https?:/, (route) =>
    route.abort("internetdisconnected"),
  );
  const page = await context.newPage();
  const errors = [],
    remote = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("request", (r) => {
    if (/^https?:/.test(r.url())) remote.push(r.url());
  });
  await page.addInitScript(() => {
    const instantiate = WebAssembly.instantiate;
    WebAssembly.instantiate = async (...args) => {
      const result = await instantiate(...args);
      window.observedMachine = (result.instance || result).exports;
      return result;
    };
    const observed = (window.observedAudio = {
      started: 0,
      ended: 0,
      maxPending: 0,
      peak: 0,
    });
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...args) {
      observed.started++;
      observed.maxPending = Math.max(
        observed.maxPending,
        observed.started - observed.ended,
      );
      this.addEventListener("ended", () => observed.ended++, { once: true });
      for (const sample of this.buffer.getChannelData(0))
        observed.peak = Math.max(observed.peak, Math.abs(sample));
      return start.apply(this, args);
    };
  });
  await page.goto(pathToFileURL(path.resolve(html)).href);
  await page.waitForFunction(
    () =>
      !document.getElementById("play").disabled ||
      !document.getElementById("error").hidden,
  );
  assert(
    await page.locator("#play").isEnabled(),
    await page.locator("#error").textContent(),
  );
  await page.locator("#play").click(); // A user gesture unlocks WebAudio.
  await page.locator("#replay").setInputFiles(replay);
  await page.waitForFunction(
    () =>
      document.getElementById("status").textContent === "Replay en cours" ||
      !document.getElementById("error").hidden,
  );
  assert.equal(
    await page.locator("#status").textContent(),
    "Replay en cours",
    await page.locator("#error").textContent(),
  );
  if (engine === "webkit") await context.setOffline(true);
  const started = Date.now();
  const memory = await page.evaluate(
    () => window.observedMachine.memory.buffer.byteLength,
  );
  await page.waitForFunction(
    (n) => window.observedMachine.pr_stat(0) >= n,
    target,
    { polling: 100, timeout: Math.ceil(target / 40) * 1000 + 60000 },
  );
  const actual = await page.evaluate(async () => {
    document.getElementById("play").click(); // Freeze both the Canvas and the observed core.
    const e = window.observedMachine;
    const pixels = document
      .getElementById("canvas")
      .getContext("2d")
      .getImageData(0, 0, 320, 224).data;
    const hash = (bytes) =>
      Array.from(new Uint8Array(bytes), (n) =>
        n.toString(16).padStart(2, "0"),
      ).join("");
    return {
      frame: e.pr_stat(0),
      watchdog_resets: e.pr_stat(6),
      pc: e.pr_stat(7),
      unsupported_bank_writes: e.pr_stat(10),
      wasm_memory_bytes: e.memory.buffer.byteLength,
      rgba_sha256: hash(await crypto.subtle.digest("SHA-256", pixels)),
      audio: { ...window.observedAudio },
    };
  });
  const elapsed = (Date.now() - started) / 1000;
  assert.equal(actual.wasm_memory_bytes, memory);
  assert.equal(actual.watchdog_resets, 0);
  assert.equal(actual.unsupported_bank_writes, 0);
  assert(actual.audio.peak > 0 && actual.audio.started >= target * 0.98);
  assert.deepEqual(errors, []);
  assert.deepEqual(remote, []);
  const png = path.join(folder, "final.png");
  const { stdout } = await promisify(execFile)(path.resolve(cli), [
    "--json",
    "render",
    "--cart",
    cart,
    "--replay",
    replay,
    "--frame",
    String(actual.frame),
    "--out",
    png,
  ]);
  const native = JSON.parse(stdout).data;
  const digest = (b) => createHash("sha256").update(b).digest("hex");
  assert.equal(actual.rgba_sha256, native.rgba_sha256);
  assert.equal(actual.pc, native.stats.pc);
  const result = {
    status: "PASS",
    engine,
    browser: browser.version(),
    expected_min_frames: target,
    start_utc: new Date(started).toISOString(),
    real_play_seconds: elapsed,
    ...actual,
    cartridge_sha256: native.cartridge_sha256,
    cli_sha256: digest(await fs.readFile(cli)),
    html_sha256: digest(await fs.readFile(html)),
    replay_sha256: digest(await fs.readFile(replay)),
    native_rgba_sha256: native.rgba_sha256,
    remote_requests: remote.length,
  };
  await fs.writeFile(
    path.join(folder, "run.json"),
    JSON.stringify(result, null, 2) + "\n",
  );
  console.log(JSON.stringify(result));
} finally {
  await browser.close();
}
