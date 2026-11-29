import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { chromium, webkit } from "playwright-core";

const root = fileURLToPath(new URL("../../", import.meta.url));
const [html, output, ...browsers] = process.argv.slice(2);
if (!html || !output)
  throw Error(
    "node runner.mjs <offline.html> <results-directory> [chromium webkit]",
  );
const fixture = path.join(root, "tests/fixtures/dodge-replay.json");
const recording = JSON.parse(await fs.readFile(fixture, "utf8"));
const goldens = JSON.parse(
  await fs.readFile(path.join(root, "tests/golden/frames.json"), "utf8"),
);
const hash = (data) => createHash("sha256").update(data).digest("hex");
const engines = { chromium, webkit };
await fs.mkdir(output, { recursive: true });

// The SCORE label is drawn by the game in FIX. Its region is independent of moving sprites.
async function waitForGameHud(page) {
  await page.waitForFunction(async () => {
    const pixels = document
      .querySelector("canvas")
      .getContext("2d")
      .getImageData(16, 8, 40, 8).data;
    const actual = Array.from(
      new Uint8Array(await crypto.subtle.digest("SHA-256", pixels)),
      (n) => n.toString(16).padStart(2, "0"),
    ).join("");
    return (
      actual ===
      "8523c01e98a67f24601ee3f8d5ca5ea1cf7937e40071ad042a6cc8a02a57c86f"
    );
  });
}
async function verify(engineName) {
  const engine = engines[engineName];
  if (!engine) throw Error("Unknown browser " + engineName);
  const browser = await engine.launch({
    headless: true,
    ...(engineName === "chromium" && process.env.PIXELRONIN_CHROME
      ? { executablePath: process.env.PIXELRONIN_CHROME }
      : {}),
  });
  try {
    const context = await browser.newContext({
      viewport: { width: 1050, height: 850 },
      locale: "fr-FR",
      acceptDownloads: true,
      offline: engineName === "chromium",
    });
    await context.route(/^https?:/, (route) =>
      route.abort("internetdisconnected"),
    );
    await context.addInitScript(() => {
      window.testAudioPeak = 0;
      const start = AudioBufferSourceNode.prototype.start;
      AudioBufferSourceNode.prototype.start = function (...args) {
        const samples = this.buffer?.getChannelData(0);
        if (samples)
          for (const sample of samples)
            window.testAudioPeak = Math.max(
              window.testAudioPeak,
              Math.abs(sample),
            );
        return start.apply(this, args);
      };
    });
    const page = await context.newPage();
    const errors = [],
      remote = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("request", (r) => {
      if (/^https?:/.test(r.url())) remote.push(r.url());
    });
    await page.goto(pathToFileURL(path.resolve(html)).href);
    const status = page.locator("#status");
    await page.waitForFunction(() => !document.getElementById("play").disabled);
    assert.equal(await page.locator("html").getAttribute("lang"), "en");
    assert.equal(
      await page.getByRole("button", { name: "Play", exact: true }).count(),
      1,
    );
    assert.equal(
      await page.getByLabel("Import ROM", { exact: true }).count(),
      1,
    );
    assert.equal(
      await page.getByRole("button", { name: "Export ROM" }).count(),
      1,
    );
    assert.equal(await status.textContent(), "Ready to play");
    assert.equal(await page.title(), "Ronin Dodge · PixelRonin");
    const package64 = await page.locator("#cartridge").textContent();
    const zip = Buffer.from(package64.trim(), "base64");
    const zipHash = hash(zip);
    const checked = await page.evaluate(
      async ({ events, goldens }) => {
        const b64 = (id) =>
          Uint8Array.from(
            atob(document.getElementById(id).textContent.trim()),
            (c) => c.charCodeAt(0),
          );
        const bytes = b64("cartridge");
        const module = await WebAssembly.compile(b64("kernel"));
        const digest = async (data) =>
          Array.from(
            new Uint8Array(await crypto.subtle.digest("SHA-256", data)),
            (b) => b.toString(16).padStart(2, "0"),
          ).join("");
        const result = {
          imports: WebAssembly.Module.imports(module),
          samples: {},
          audio_peak: 0,
        };
        for (const [mode, expected] of Object.entries(goldens)) {
          const e = (await WebAssembly.instantiate(module, {})).exports;
          if (e.pr_abi() !== 1) throw Error("ABI");
          const at = e.pr_reserve(bytes.length);
          new Uint8Array(e.memory.buffer).set(bytes, at);
          if (e.pr_load() !== 0) throw Error("Invalid ROM");
          const last = Math.max(...Object.keys(expected).map(Number));
          let p = 0,
            mask = 0;
          for (let f = 1; f <= last; f++) {
            if (mode === "replay" && events[p]?.frame === f)
              mask = events[p++].buttons;
            if (e.pr_step(mask)) throw Error("Emulator stopped");
            if (e.pr_stat(6) !== 0 || e.pr_stat(0) !== f)
              throw Error("Timing or reset");
            const pcm = new Int16Array(
              e.memory.buffer,
              e.pr_audio(),
              e.pr_stat(1) * 2,
            );
            for (const sample of pcm)
              result.audio_peak = Math.max(result.audio_peak, Math.abs(sample));
            if (expected[f]) {
              const pixels = new Uint8Array(
                e.memory.buffer,
                e.pr_pixels(),
                320 * 224 * 4,
              );
              result.samples[mode + "/" + f] = await digest(pixels);
            }
          }
        }
        return result;
      },
      { events: recording.events, goldens },
    );
    assert.deepEqual(checked.imports, []);
    for (const [mode, expected] of Object.entries(goldens)) {
      for (const [f, digest] of Object.entries(expected))
        assert.equal(checked.samples[mode + "/" + f], digest);
    }
    assert(checked.audio_peak > 0);
    await page.screenshot({
      path: path.join(output, engineName + "-desktop.png"),
      fullPage: true,
    });
    const canvas = () => page.locator("canvas").evaluate((c) => c.toDataURL());
    const readyImage = await canvas();
    await page.locator("#play").click();
    assert.equal(await status.textContent(), "Playing");
    await page.keyboard.press("Space");
    await waitForGameHud(page);
    await page.waitForFunction(() => window.testAudioPeak > 0);
    checked.web_audio_peak = await page.evaluate(() => window.testAudioPeak);
    await page.keyboard.press("KeyP");
    assert.equal(await status.textContent(), "Paused");
    const paused = await canvas();
    await page.waitForTimeout(120);
    assert.equal(await canvas(), paused);
    await page.keyboard.press("KeyR");
    await page.waitForFunction(
      () => document.querySelector("#status").textContent === "Ready to play",
    );
    assert.equal(await canvas(), readyImage);
    await page.evaluate(() => {
      Object.defineProperty(navigator, "getGamepads", {
        configurable: true,
        value: () => [
          {
            mapping: "standard",
            buttons: [{ pressed: true }],
            axes: [0, 0],
          },
        ],
      });
    });
    await page.locator("#play").click();
    await waitForGameHud(page);
    await page.locator("#play").click();
    await page.evaluate(() => delete navigator.getGamepads);
    await page.locator("#reset").click();
    await page.waitForFunction(
      () => document.querySelector("#status").textContent === "Ready to play",
    );
    await page.locator("#mute").click();
    assert.equal(
      await page.locator("#mute").getAttribute("aria-pressed"),
      "true",
    );
    await page.locator("#mute").click();
    const downloadPromise = page.waitForEvent("download");
    await page.locator("#export").click();
    const download = await downloadPromise;
    assert.equal(hash(await fs.readFile(await download.path())), zipHash);
    await page.locator("#import").setInputFiles({
      name: "bad.zip",
      mimeType: "application/zip",
      buffer: Buffer.from("invalid"),
    });
    await page.waitForFunction(() => !document.getElementById("error").hidden);
    assert.equal(await canvas(), readyImage);
    await page.locator("#import").setInputFiles({
      name: "test.zip",
      mimeType: "application/zip",
      buffer: zip,
    });
    await page.waitForFunction(() => document.getElementById("error").hidden);
    await page.locator("#replay").setInputFiles({
      name: "other.json",
      mimeType: "application/json",
      buffer: Buffer.from(
        JSON.stringify({ ...recording, cartridge_sha256: "0".repeat(64) }),
      ),
    });
    await page.waitForFunction(() =>
      document
        .getElementById("error")
        .textContent.includes("different cartridge"),
    );
    await page.locator("#replay").setInputFiles(fixture);
    await page.waitForFunction(
      () => document.getElementById("status").textContent === "Playing replay",
    );
    await waitForGameHud(page);
    await page.evaluate(() => window.dispatchEvent(new Event("blur")));
    assert.equal(await status.textContent(), "Paused");
    await page.setViewportSize({ width: 375, height: 740 });
    const overflow = await page.evaluate(() =>
      [...document.querySelectorAll("body *")]
        .filter((el) => el.getBoundingClientRect().right > innerWidth + 1)
        .map((el) => [
          el.tagName,
          el.className,
          el.getBoundingClientRect().right,
        ]),
    );
    assert.deepEqual(overflow, []);
    const mobile = await browser.newContext({
      viewport: { width: 375, height: 740 },
      hasTouch: true,
    });
    await mobile.route(/^https?:/, (route) =>
      route.abort("internetdisconnected"),
    );
    const touch = await mobile.newPage();
    await touch.goto(pathToFileURL(path.resolve(html)).href);
    await touch.waitForFunction(
      () => !document.getElementById("play").disabled,
    );
    assert.equal(
      await touch.locator("canvas").evaluate((c) => c.toDataURL()),
      readyImage,
    );
    await touch.screenshot({
      path: path.join(output, engineName + "-mobile.png"),
      fullPage: true,
    });
    await touch.locator('[data-pad="16"]').tap();
    await waitForGameHud(touch);
    await mobile.close();
    checked.tested_inputs = [
      "keyboard",
      "standard virtual gamepad",
      "touch tap",
    ];
    assert.deepEqual(errors, []);
    assert.deepEqual(remote, []);
    return {
      engine: engineName,
      version: browser.version(),
      browser_locale: await page.evaluate(() => navigator.language),
      player_language: await page.locator("html").getAttribute("lang"),
      cartridge_sha256: zipHash,
      ...checked,
      remote_requests: remote.length,
      status: "PASS",
    };
  } finally {
    await browser.close();
  }
}
for (const engine of browsers.length ? browsers : ["chromium", "webkit"]) {
  const result = await verify(engine);
  console.log(JSON.stringify(result));
  await fs.writeFile(
    path.join(output, engine + ".json"),
    JSON.stringify(result, null, 2) + "\n",
  );
}
