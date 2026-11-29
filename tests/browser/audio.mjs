import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { chromium, webkit } from "playwright-core";
import { studioBackend } from "./studio-backend.mjs";

const [app, dest, ...engines] = process.argv.slice(2);
if (!app || !dest)
  throw Error(
    "Usage: node tests/browser/audio.mjs APP OUTPUT [chromium|webkit]",
  );
const repo = fileURLToPath(new URL("../../", import.meta.url));
const res = path.resolve(app, "Contents/Resources"),
  cli = path.join(res, "SDK/bin/pixelronin");
await fs.mkdir(dest, { recursive: true });
function mids() {
  const payload = [
    0, 0x90, 60, 115, 0, 0x90, 64, 95, 96, 0x80, 60, 0, 0, 0x80, 64, 0, 0, 255,
    47, 0,
  ];
  return Buffer.from([
    ...Buffer.from("MThd"),
    0,
    0,
    0,
    6,
    0,
    0,
    0,
    1,
    0,
    96,
    ...Buffer.from("MTrk"),
    0,
    0,
    0,
    payload.length,
    ...payload,
  ]);
}
async function verify(engine) {
  const tmp = await fs.mkdtemp(path.resolve(dest, engine + "-")),
    project = path.join(tmp, "Studio Audio.wdoc");
  let browser, backend, page;
  const errors = [],
    network = [];
  try {
    backend = studioBackend(cli, path.join(tmp, "cache"), process.env);
    await backend.request({ method: "create", path: project });
    browser = await { chromium, webkit }[engine].launch({
      headless: true,
      ...(engine === "chromium" && process.platform === "darwin"
        ? {
            executablePath:
              process.env.PIXELRONIN_CHROME ||
              "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
          }
        : {}),
    });
    const context = await browser.newContext({
      viewport: { width: 1555, height: 1011 },
    });
    await context.route(/^https?:/i, (r) => {
      network.push(r.request().url());
      return r.abort();
    });
    await context.exposeBinding("studioCall", async (_, message) => {
      if (message.method === "recent") return [];
      if (message.method === "edited") return true;
      if (message.method === "boot")
        return backend.request({ method: "open", path: project });
      return backend.request(message);
    });
    await context.addInitScript(() => {
      if (window === window.top)
        Object.defineProperty(window, "webkit", {
          configurable: true,
          value: {
            messageHandlers: {
              studio: { postMessage: (m) => window.studioCall(m) },
            },
          },
        });
      window.probe = { buffers: 0, peak: 0, commands: [] };
      const start = AudioBufferSourceNode.prototype.start;
      AudioBufferSourceNode.prototype.start = function (...args) {
        for (const v of this.buffer?.getChannelData(0) || [])
          window.probe.peak = Math.max(window.probe.peak, Math.abs(v));
        window.probe.buffers++;
        return start.apply(this, args);
      };
      addEventListener("message", (e) => {
        if (e.data?.pixelronin === "audition")
          window.probe.commands.push(e.data.commands);
      });
    });
    page = await context.newPage();
    page.setDefaultTimeout(10000);
    const open = async () => {
      page.on("pageerror", (e) => errors.push(e.message));
      await page.goto(pathToFileURL(path.join(res, "Editor/index.html")).href);
      await page.locator("[data-panel=audio]:enabled").click();
      await page.locator("#sound-new").waitFor();
    };
    const q = (sel) => page.locator(sel),
      click = (sel) => q(sel).click();
    const change = async (sel, value) => {
      await q(sel).fill(String(value));
      await q(sel).press("Tab");
    };
    const confirm = async (name) => {
      await q("dialog[open] input[type=text]").first().fill(name);
      await q("dialog[open] button[type=submit]").click();
      await q("dialog[open]").waitFor({ state: "hidden" });
    };
    const save = async () => {
      await click("#save");
      await page.waitForFunction(
        () =>
          document.getElementById("save").textContent === "Save" &&
          !document.getElementById("save").disabled,
      );
    };
    const shot = async (name) => {
      await page.screenshot({ path: path.join(tmp, name + ".png") });
    };
    const read = async () =>
      JSON.parse(
        Buffer.from(
          (
            await backend.request({
              method: "read",
              path: "assets/audio-library.json",
            })
          ).content,
          "base64",
        ),
      );
    await open();
    assert.equal(await q("[data-sound-item]").count(), 2);
    await shot("music");
    assert.equal(await q("#save").innerText(), "Save");
    await click("#sound-play");
    await page.waitForFunction(() => window.probe.peak > 0.002, null, {
      timeout: 30000,
    });
    await click("#sound-play");
    assert.equal(await q("#sound-play").innerText(), "Resume");
    await click("#sound-play");
    await click("#sound-stop");
    await click(".arr-clip[data-track='7'][data-block='0']");
    const drum = await q("#sound-note-grid").boundingBox();
    await page.mouse.click(
      drum.x + drum.width * 0.6,
      drum.y + drum.height * 0.5,
    );
    await click("#sound-undo");
    await click(".arr-clip[data-track='0'][data-block='0']");
    await click("#sound-duplicate");
    await confirm("Bridge melody");
    await change("#song-bpm", 126);
    await click("#sound-rename");
    await confirm("Bridge reprise");
    await q("#sound-block-menu").selectOption("new");
    await q("dialog[open] input[aria-label=Measures]").fill("8");
    await confirm("Ending");
    await q("#sound-block-menu").selectOption("use:ending");
    await q("#sound-grid-page").selectOption("1");
    const roll = await q("#sound-note-grid").boundingBox();
    await page.mouse.click(
      roll.x + roll.width * 0.35,
      roll.y + roll.height * 0.47,
    );
    await q("#sound-delete-note").waitFor({ state: "attached" });
    await click("#save");
    await page.waitForFunction(
      () =>
        !document.getElementById("save").disabled &&
        document.getElementById("save").textContent === "Save",
    );
    let lib = await read();
    let song = lib.songs.find((s) => s.name === "Bridge reprise");
    assert.equal(song.bpm, 126);
    assert.equal(song.order.filter((id) => id === "ending").length, 2);
    const ending = song.patterns.find((x) => x.id === "ending");
    assert.equal(ending.notes.length, 1);
    assert(ending.notes[0].step >= 64);
    await click("#sound-tab-effects");
    await q("#sample-waveform").waitFor();
    await q("#cut-start_ms").waitFor();
    await shot("effects");
    await change("#layer-offset", 35);
    await change("#cut-start_ms", 12);
    await change("#cut-end_ms", 145);
    await change("#cut-fade_out_ms", 24);
    await click("#sample-normalize");
    await q("#effect-priority").selectOption("2");
    await click("#effect-with-music");
    await page.waitForFunction(
      () =>
        document.getElementById("status").textContent.includes("YM2610") &&
        window.probe.buffers > 5,
    );
    await click("#sound-stop");
    await save();
    lib = await read();
    let fx = lib.effects.find((e) => e.id === "hit");
    assert.equal(fx.layers[0].offset_ms, 35);
    assert.equal(fx.layers[0].cut.end_ms, 145);
    assert.equal(fx.layers[0].cut.normalize, true);
    await click("#effect-add-layer");
    await confirm("Synth tail");
    await q("#effect-envelope").waitFor();
    await q('[aria-label="Envelope curve"]').selectOption("pitch");
    const env = await q("#effect-envelope").boundingBox();
    await page.mouse.click(env.x + env.width * 0.48, env.y + env.height * 0.32);
    await save();
    lib = await read();
    assert.equal(
      lib.effects.find((e) => e.id === "hit").layers.at(-1).envelope.length,
      3,
    );
    await q("#sound-wav").setInputFiles(
      path.join(repo, "sdk/audio/studio-drum.wav"),
    );
    await confirm("Field drum");
    await save();
    lib = await read();
    assert(lib.samples.some((x) => x.id === "field_drum"));
    assert(lib.effects.some((x) => x.id === "field_drum"));
    await click("#sound-tab-music");
    await q("#sound-midi").setInputFiles({
      name: "Two voices.mid",
      mimeType: "audio/midi",
      buffer: mids(),
    });
    const map = q("dialog[open]");
    await map.locator("input[type=text]").fill("Mapped chord");
    await map.getByLabel("Channel 1 FM preset").selectOption("Glass bell");
    await map.getByRole("button", { name: "Import song" }).click();
    await q("[data-sound-item=mapped_chord]").waitFor();
    await save();
    lib = await read();
    song = lib.songs.find((x) => x.id === "mapped_chord");
    assert.deepEqual(
      song.patterns[0].notes.map((n) => n.voice),
      [0, 1],
    );
    assert(song.tracks.every((t) => t.instrument.preset === "Glass bell"));
    await click("#sound-tab-effects");
    await click("[data-sound-item=hit]");
    await q("#effect-music").selectOption("mapped_chord");
    await click("#sound-in-game");
    await page.waitForFunction(
      () =>
        document.getElementById("workbench").dataset.view === "game" &&
        document.getElementById("game-frame"),
      null,
      { timeout: 30000 },
    );
    const frame = await (await q("#game-frame").elementHandle()).contentFrame();
    await frame.locator("#canvas").click();
    await frame.waitForFunction(
      () => window.probe.commands.length > 0 && window.probe.peak > 0.0005,
      null,
      { timeout: 20000 },
    );
    await shot("game");
    const result = await frame.evaluate(() => window.probe);
    assert.deepEqual(result.commands.at(-1), [song.command, fx.command]);
    await page.close();
    page = await context.newPage();
    await open();
    await q("[data-sound-item=bridge_melody]").click();
    assert.equal(await q("#song-bpm").inputValue(), "126");
    await click("#sound-tab-effects");
    await q("[data-sound-item=hit]").click();
    await q("#cut-start_ms").waitFor();
    assert.equal(await q("#cut-start_ms").inputValue(), "12");
    await page.setViewportSize({ width: 780, height: 532 });
    await click("#sound-inspector-toggle");
    await q("#layer-source").waitFor();
    await shot("compact");
    assert(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    );
    await click(".sound-inspector-close");
    await click('[data-panel="manual"]');
    await q("#manual-query").fill("ADPCM");
    await page.waitForFunction(() =>
      document.querySelector("#manual-results [data-id=music]"),
    );
    await click("#manual-results [data-id=music]");
    await q("#manual-page .match").waitFor();
    assert.deepEqual(errors, []);
    assert.deepEqual(network, []);
    const data = {
      engine,
      project,
      music: song.name,
      game_peak: result.peak,
      game_commands: result.commands.at(-1),
      checks:
        "save/reopen, arrangement, piano, WAV, trim, MIDI chord, synth envelope, chip playback, in-game mix, embedded manual",
    };
    await fs.writeFile(
      path.join(tmp, "report.json"),
      JSON.stringify(data, null, 2),
    );
    console.log(JSON.stringify(data));
  } catch (e) {
    console.error(tmp, errors);
    if (page) {
      console.error(
        await page.locator("#status").textContent(),
        await page.locator("#error-detail").textContent(),
      );
      for (const frame of page.frames())
        console.error(
          await frame
            .evaluate(() => ({
              url: location.href.slice(0, 80),
              probe: window.probe,
              status: document.getElementById("status")?.textContent,
            }))
            .catch(() => null),
        );
    }
    throw e;
  } finally {
    await browser?.close();
    backend?.stop();
  }
}
for (const e of engines.length ? engines : ["chromium", "webkit"])
  await verify(e);
