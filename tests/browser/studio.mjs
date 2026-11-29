import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs/promises";
import path from "node:path";
import { verifyGraphics } from "./graphics.mjs";
import { studioBackend } from "./studio-backend.mjs";
import { pathToFileURL } from "node:url";
import { chromium, webkit } from "playwright-core";

const [bundle, destination, ...requested] = process.argv.slice(2);
if (!bundle || !destination)
  throw Error(
    "node tests/browser/studio.mjs 'PixelRonin Studio.app' OUTPUT [chromium|webkit]",
  );
const root = path.resolve(bundle, "Contents/Resources");
const cli = path.join(root, "SDK/bin/pixelronin");
const output = path.resolve(destination);
const chrome =
  process.env.PIXELRONIN_CHROME ||
  (await fs.access(chromium.executablePath()).then(
    () => undefined,
    () =>
      process.platform === "darwin"
        ? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
        : undefined,
  ));
const env = {
  PATH: "/usr/bin:/bin",
  HOME: process.env.HOME,
  TMPDIR: process.env.TMPDIR,
  LC_ALL: "C",
};
await fs.mkdir(output, { recursive: true });
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");

const sdk = (cache) => studioBackend(cli, cache, env);
const command = (...args) =>
  JSON.parse(
    execFileSync(cli, ["--json", ...args], {
      env,
      encoding: "utf8",
      maxBuffer: 16 * 1024 * 1024,
    }),
  ).data;
function instrument() {
  if (window.studioTestAudio) return;
  const instantiate = WebAssembly.instantiate;
  WebAssembly.instantiate = async function (...args) {
    const result = await instantiate.apply(this, args);
    window.studioTestMachine = (result.instance || result).exports;
    return result;
  };
  const samples = (window.studioTestAudio = {
    buffers: 0,
    peak: 0,
    oscillators: 0,
  });
  window.studioEvents = [];
  window.addEventListener("click", (e) => {
    window.studioEvents.push([
      e.target.id || e.target.tagName,
      document.getElementById("status")?.textContent,
    ]);
    if (window.studioEvents.length > 10) window.studioEvents.shift();
  });
  const start = AudioBufferSourceNode.prototype.start;
  AudioBufferSourceNode.prototype.start = function (...args) {
    samples.buffers++;
    for (const value of this.buffer?.getChannelData(0) || [])
      samples.peak = Math.max(samples.peak, Math.abs(value));
    return start.apply(this, args);
  };
  const os = OscillatorNode.prototype.start;
  OscillatorNode.prototype.start = function (...args) {
    samples.oscillators++;
    return os.apply(this, args);
  };
  if (window === window.top) {
    Object.defineProperty(window, "webkit", {
      configurable: true,
      value: {
        messageHandlers: {
          studio: { postMessage: (args) => window.studioTestCall(args) },
        },
      },
    });
  }
}
async function verify(engineName) {
  const viewport =
    engineName === "webkit"
      ? { width: 780, height: 532 }
      : { width: 1250, height: 800 };
  const folder = await fs.mkdtemp(path.join(output, engineName + "-"));
  const project = path.join(folder, "Game Ω.wdoc"),
    cache = path.join(folder, "cache");
  const browser = await { chromium, webkit }[engineName].launch({
    headless: true,
    ...(engineName === "chromium" && chrome ? { executablePath: chrome } : {}),
  });
  let backend = sdk(cache),
    selectPath = project,
    currentPath = null,
    boot = null,
    recent = [],
    dirty = false;
  let page, context, delaySave;
  const reports = [],
    errors = [],
    requests = [];
  const metrics = {};
  try {
    async function windowForProject(openAtBoot = null) {
      boot = openAtBoot;
      context = await browser.newContext({
        viewport,
        locale: "fr-FR",
        offline: engineName === "chromium",
      });
      await context.route(/^https?:/, (r) => r.abort("internetdisconnected"));
      await context.exposeBinding(
        "studioTestCall",
        async ({ frame, page: sender }, data) => {
          assert.equal(frame, sender.mainFrame());
          let method = data.method;
          if (method === "edited") {
            dirty = data.dirty;
            return true;
          }
          if (method === "recent") return recent;
          if (method === "boot") {
            if (!boot) return null;
            method = "open";
            data = { path: boot };
          }
          if (method === "chooseOpen" || method === "openRecent") {
            method = "open";
            data = { path: selectPath };
          }
          if (method === "chooseNew") {
            method = "create";
            data = { path: selectPath };
          }
          if (method === "chooseCopy") {
            method = "copy";
            data = { ...data, path: selectPath };
          }
          const result = await backend.request({ ...data, method });
          if (result?.html) {
            // A srcdoc parser can reach the runner before browser automation installs
            // its document-start script. Measure the real machine before the first script executes.
            result.html = result.html.replace(
              "<head>",
              "<head><script>(" + instrument.toString() + ")()</script>",
            );
          }
          if (method === "save" && delaySave) {
            const wait = delaySave;
            delaySave = null;
            wait.written();
            await wait.acknowledgment;
          }
          if (["create", "open", "copy"].includes(method)) {
            currentPath = result.path;
            recent = [currentPath, ...recent.filter((p) => p !== currentPath)];
          }
          if (method === "build")
            reports.push({
              sha: result.sha256,
              report: result.report,
              hit: result.cache_hit,
            });
          return result;
        },
      );
      await context.addInitScript(instrument);
      page = await context.newPage();
      page.setDefaultTimeout(10000);
      page.on("pageerror", (e) => errors.push(e.message));
      page.on("request", (r) => {
        if (/^https?:/.test(r.url())) requests.push(r.url());
      });
      await page.goto(pathToFileURL(path.join(root, "Editor/index.html")).href);
    }
    const ready = () =>
      page.waitForFunction(
        () =>
          document.querySelector("#source-list")?.value === "src/main.c" &&
          !document.querySelector("#build").disabled,
      );
    const click = (id) => page.locator("#" + id).click();
    const selectPanel = async (name) => {
      await page.locator("[data-panel='" + name + "']").click();
      if (name === "audio") {
        await page.waitForFunction(
          () =>
            document.querySelector("#sound-classic") ||
            !document.querySelector("#classic-audio").hidden,
        );
        if (await page.locator("#sound-classic").isVisible())
          await click("sound-classic");
      }
    };
    const change = async (id, value) => {
      await page.locator("#" + id).fill(String(value));
      await page.locator("#" + id).press("Tab");
    };
    const source = () => page.getByRole("textbox", { name: "Source code" });
    async function setCode(text) {
      await source().click();
      await source().press("Meta+a");
      await page.keyboard.insertText(text);
      await page.waitForFunction(
        (s) =>
          window.PixelLibraries.EditorView.findFromDOM(
            document.querySelector(".cm-editor"),
          ).state.sliceDoc() === s,
        text,
      );
    }
    const currentCode = () =>
      page.evaluate(() =>
        window.PixelLibraries.EditorView.findFromDOM(
          document.querySelector(".cm-editor"),
        ).state.sliceDoc(),
      );
    async function build() {
      const before = reports.length;
      await click("build");
      await page.waitForFunction(
        () => {
          const log = document.querySelector("#build-output");
          return (
            !document.querySelector("#build").disabled &&
            (log.textContent.includes("Build succeeded") ||
              log.textContent.includes("Build failed"))
          );
        },
        undefined,
        { timeout: 60000 },
      );
      assert.equal(
        reports.length,
        before + 1,
        await page.locator("#build-output").innerText(),
      );
      await page.locator("#game-play:enabled").waitFor();
      return reports.at(-1);
    }
    const tile = () =>
      page.locator("#tile-canvas").evaluate((c) => c.toDataURL());
    async function dot(canvas, x, y) {
      await canvas.scrollIntoViewIfNeeded();
      const b = await canvas.boundingBox();
      assert(b);
      await canvas.click({ position: { x: b.width * x, y: b.height * y } });
    }
    await windowForProject();
    await page.locator("#welcome:visible").waitFor();
    await click("project-menu");
    await page.locator("#project-actions [data-command=new]").click();
    await ready();
    assert.equal(await page.locator("#project-name").innerText(), "Game Ω");
    const baseline = await build();
    const source0 = await currentCode(),
      edited = source0.replace(
        "game_x = 227; game_y = 146;",
        "game_x = 202; game_y = 151;",
      );
    assert.notEqual(edited, source0);
    await setCode(edited);
    const afterCode = await build();
    assert.notEqual(
      afterCode.report.chip_sha256["pr-p1.p1"],
      baseline.report.chip_sha256["pr-p1.p1"],
    );
    for (const chip of ["pr-c1.c1", "pr-c2.c2", "pr-s1.s1", "pr-m1.m1"])
      assert.equal(
        afterCode.report.chip_sha256[chip],
        baseline.report.chip_sha256[chip],
      );
    await click("code-find");
    await page.locator(".cm-search input").first().fill("game_x");
    await source().press("Escape");
    await selectPanel("sprites");
    if (await page.locator("#open-atlases").isVisible())
      await click("open-atlases");
    await page.locator("#tile-canvas").waitFor();
    const before = await tile();
    const paints = page.locator("#palette button");
    await paints.nth(4).click();
    await dot(page.locator("#tile-canvas"), 0.22, 0.22);
    await page.waitForFunction(
      () => !document.querySelector("#sprite-undo").disabled,
    );
    const drawn = await tile();
    assert.notEqual(drawn, before);
    await click("sprite-undo");
    await page.waitForFunction(
      (s) => document.querySelector("#tile-canvas").toDataURL() === s,
      before,
    );
    await click("sprite-redo");
    await page.waitForFunction(
      (s) => document.querySelector("#tile-canvas").toDataURL() === s,
      drawn,
    );
    await page.locator("#atlas-select").selectOption("fix");
    await page.waitForFunction(
      () => document.querySelector("#tile-canvas").width === 8,
    );
    const beforeFix = await tile();
    await page.locator("#palette button").first().click();
    await dot(page.locator("#tile-canvas"), 0.45, 0.45);
    const fixed = await tile();
    assert.notEqual(fixed, beforeFix);
    const afterArt = await build();
    assert(
      ["pr-c1.c1", "pr-c2.c2"].some(
        (n) =>
          afterArt.report.chip_sha256[n] !== afterCode.report.chip_sha256[n],
      ),
    );
    assert.notEqual(
      afterArt.report.chip_sha256["pr-s1.s1"],
      afterCode.report.chip_sha256["pr-s1.s1"],
    );
    assert.equal(
      afterArt.report.chip_sha256["pr-m1.m1"],
      afterCode.report.chip_sha256["pr-m1.m1"],
    );
    await selectPanel("audio");
    await page.locator("#bpm").waitFor();
    await page.locator("#bpm").fill("144");
    await page.waitForFunction(
      () => document.getElementById("save").textContent.includes("•"),
      null,
      { timeout: 2000 },
    );
    await page.locator("#bpm").press("Meta+s");
    await page.waitForFunction(
      () => document.getElementById("status").textContent === "Project saved",
    );
    const savedTempo = await backend.request({
      method: "read",
      path: "assets/audio.json",
    });
    assert.equal(
      JSON.parse(Buffer.from(savedTempo.content, "base64").toString("utf8"))
        .bpm,
      144,
    );
    await page.locator("#volume-0").fill("9");
    await click("step-0-1");
    assert.equal(
      await page.locator("#step-0-1").getAttribute("aria-pressed"),
      "true",
      "Clicking the next step should also commit the volume field",
    );
    const retainedNote = await page.locator("#step-0-14 span").innerText();
    await page.locator("#steps").fill("1");
    await page.locator("#steps").fill("17");
    await click("step-0-2");
    assert.equal(
      await page.locator("#step-0-2").getAttribute("aria-pressed"),
      "true",
    );
    assert.equal(
      await page.locator("#step-0-14 span").innerText(),
      retainedNote,
    );
    assert.equal(await page.locator("#steps-0 button").count(), 17);
    await page.locator("#steps").fill("16");
    await click("step-0-0");
    await page.locator("#octave").fill("5");
    await page.locator(".piano button").first().click();
    assert.equal(await page.locator("#step-note").inputValue(), "72");
    await page.locator("#step-note").selectOption("70");
    await click("step-1-3");
    await page.locator("#step-note").selectOption("48");
    async function startAudition() {
      const before = await page.evaluate(
        () => window.studioTestAudio.oscillators,
      );
      await click("audition");
      await page.waitForFunction(
        (n) => window.studioTestAudio.oscillators > n,
        before,
      );
    }
    await startAudition();
    await click("audition");
    await click("audio-effects");
    await page.locator("#effect").selectOption("2");
    await change("fx-duration", 255);
    await startAudition();
    await click("save");
    await page.waitForFunction(
      () =>
        !document.querySelector("#save").disabled &&
        document.querySelector("#save").textContent === "Save",
    );
    const afterMusic = await build();
    assert.notEqual(
      afterMusic.report.chip_sha256["pr-m1.m1"],
      afterArt.report.chip_sha256["pr-m1.m1"],
    );
    for (const chip of [
      "pr-p1.p1",
      "pr-c1.c1",
      "pr-c2.c2",
      "pr-s1.s1",
      "pr-v1.v1",
    ])
      assert.equal(
        afterMusic.report.chip_sha256[chip],
        afterArt.report.chip_sha256[chip],
      );
    await selectPanel("game");
    let child = page.frameLocator("#game-frame");
    await child.locator("#canvas").click();
    const gameFrame = await (
      await page.locator("#game-frame").elementHandle()
    ).contentFrame();
    assert(gameFrame);
    await gameFrame.waitForFunction(
      () =>
        window.studioTestMachine?.pr_stat(0) > 35 &&
        window.studioTestAudio.peak > 0,
    );
    const symbols = JSON.parse(
      await fs.readFile(
        path.join(
          cache,
          hash(currentPath),
          "build",
          afterMusic.report.cache_key,
          "symbols.json",
        ),
        "utf8",
      ),
    );
    const offset = symbols.game_x - 0x100000;
    const heroX = () =>
      gameFrame.evaluate((i) => {
        const m = window.studioTestMachine;
        return (m.pr_ram(i) << 8) | m.pr_ram(i + 1);
      }, offset);
    assert.equal(await heroX(), 202);
    await child.locator("#canvas").press("Enter");
    await gameFrame.waitForFunction(
      (i) =>
        ((window.studioTestMachine.pr_ram(i) << 8) |
          window.studioTestMachine.pr_ram(i + 1)) ===
        144,
      offset,
    );
    await page.keyboard.down("ArrowRight");
    await gameFrame.waitForFunction(
      (i) =>
        ((window.studioTestMachine.pr_ram(i) << 8) |
          window.studioTestMachine.pr_ram(i + 1)) >=
        153,
      offset,
    );
    await page.keyboard.up("ArrowRight");
    const afterRight = await heroX();
    // A standard virtual pad in the top frame traverses the same route as a physical controller.
    await page.evaluate(() => {
      window.studioTestAxes = [-1, 0];
      Object.defineProperty(navigator, "getGamepads", {
        configurable: true,
        value: () => [
          { mapping: "standard", buttons: [], axes: window.studioTestAxes },
        ],
      });
    });
    await gameFrame.waitForFunction(
      ([i, start]) =>
        ((window.studioTestMachine.pr_ram(i) << 8) |
          window.studioTestMachine.pr_ram(i + 1)) <
        start,
      [offset, afterRight],
    );
    await page.evaluate(() => {
      window.studioTestAxes[0] = 0;
    });
    metrics.hero_x = {
      title: 202,
      start: 144,
      after_keyboard_right: afterRight,
      after_virtual_pad_left: await heroX(),
    };
    metrics.play = await gameFrame.evaluate(() => ({
      frame: window.studioTestMachine.pr_stat(0),
      ...window.studioTestAudio,
    }));
    await click("game-play");
    await gameFrame.waitForFunction(
      () => document.getElementById("status").textContent === "Paused",
    );
    await click("game-reset");
    await gameFrame.waitForFunction(
      () => window.studioTestMachine.pr_stat(0) === 8,
    );
    await click("game-play");
    const png = await child.locator("#canvas").screenshot();
    metrics.preview_png_sha256 = hash(png);
    await selectPanel("manual");
    const search = page.locator("#manual-query");
    await search.fill("music_enabled");
    await page.locator("#manual-results [data-id=music] small").click();
    await page.locator("#manual-page .match").waitFor();
    assert(
      (await page.locator("#manual-page").innerText()).includes(
        "PR_MUSIC_STOP",
      ),
    );
    await search.fill("a_term_with_no_such_result");
    await page.getByText("No matching guides.").waitFor();
    await search.fill("");
    await selectPanel("code");
    await setCode(edited + "\n#error STUDIO_EXPECTED_ERROR\n");
    await click("build");
    await page.waitForFunction(
      () =>
        !document.querySelector("#build").disabled &&
        document
          .querySelector("#build-output")
          .textContent.includes("Build failed"),
    );
    await page.locator("#build-output .diagnostic").first().click();
    assert(
      (await page.locator("#code-position").innerText()).startsWith("Line "),
    );
    assert((await page.locator("#game-frame").count()) === 1);
    await setCode(edited);
    const repaired = await build();
    assert.equal(repaired.sha, afterMusic.sha);
    assert(repaired.hit);
    await context.close();
    backend.stop();
    backend = sdk(cache);
    await windowForProject();
    await page.locator("#welcome:visible").waitFor();
    selectPath = project;
    await page.locator("#welcome [data-command=open]").click();
    await ready();
    assert.equal(await currentCode(), edited);
    await selectPanel("sprites");
    if (await page.locator("#open-atlases").isVisible())
      await click("open-atlases");
    await page.waitForFunction(
      (s) => document.querySelector("#tile-canvas")?.toDataURL() === s,
      drawn,
    );
    await page.locator("#atlas-select").selectOption("fix");
    await page.waitForFunction(
      (s) => document.querySelector("#tile-canvas")?.toDataURL() === s,
      fixed,
    );
    await selectPanel("audio");
    await page.locator("#bpm").waitFor();
    assert.equal(await page.locator("#bpm").inputValue(), "144");
    assert.equal(await page.locator("#step-note").inputValue(), "70");
    await click("step-1-3");
    assert.equal(await page.locator("#step-note").inputValue(), "48");
    await click("audio-effects");
    await page.locator("#effect").selectOption("2");
    assert.equal(await page.locator("#fx-duration").inputValue(), "255");
    await selectPanel("code");
    await click("add-file");
    await page.locator("#new-path").fill("src/extra.c");
    await page.locator("#new-path").press("Enter");
    await page.waitForFunction(
      () => document.getElementById("source-list").value === "src/extra.c",
    );
    await setCode("int extra(void) { return 3; }\n");
    await click("project-menu");
    await page.locator("#project-actions [data-command=open]").click();
    await page.locator("#confirm-dialog button[value=cancel]").click();
    assert.equal(
      await page.locator("#source-list").inputValue(),
      "src/extra.c",
    );
    assert(dirty);
    selectPath = path.join(folder, "Copy from Studio.wdoc");
    await click("project-menu");
    await page.locator("#project-actions [data-command=copy]").click();
    await ready();
    await page.waitForFunction(() =>
      Array.from(document.querySelector("#source-list").options).some(
        (o) => o.value === "src/extra.c",
      ),
    );
    const checkout = path.join(folder, "CLI checkout");
    command("open", project, checkout);
    assert.equal(
      await fs.readFile(path.join(checkout, "src/main.c"), "utf8"),
      edited,
    );
    assert.equal(
      await fs.stat(path.join(checkout, "src/extra.c")).catch(() => null),
      null,
    );
    const cliBuild = command("--project", checkout, "build");
    assert.equal(hash(await fs.readFile(cliBuild.package)), afterMusic.sha);
    selectPath = checkout;
    await click("project-menu");
    await page.locator("#project-actions [data-command=open]").click();
    await ready();
    assert.equal(await currentCode(), edited);
    const copy = path.join(folder, "Copy checkout");
    command("open", path.join(folder, "Copy from Studio.wdoc"), copy);
    assert.match(
      await fs.readFile(path.join(copy, "src/extra.c"), "utf8"),
      /return 3/,
    );
    const chooseProjectAction = async (action) => {
      await click("project-menu");
      await page
        .locator("#project-actions [data-command=" + action + "]")
        .click();
    };
    const clean = () =>
      page.waitForFunction(() => {
        const save = document.getElementById("save");
        return !save.disabled && save.textContent === "Save";
      });
    // The real SDK has written the first snapshot while the user types back to its previous content.
    let acknowledge, written;
    const onDisk = new Promise((resolve, reject) => {
      written = resolve;
      AbortSignal.timeout(10000).addEventListener(
        "abort",
        () => reject(Error("The SDK did not acknowledge the save.")),
        { once: true },
      );
    });
    delaySave = {
      written,
      acknowledgment: new Promise((resolve) => {
        acknowledge = resolve;
      }),
    };
    const sourcePath = path.join(checkout, "src/main.c");
    const inFlight = edited + "\n/* Save in progress */\n";
    await setCode(inFlight);
    await click("save");
    await onDisk;
    assert.equal(await fs.readFile(sourcePath, "utf8"), inFlight);
    await setCode(edited);
    acknowledge();
    await page.waitForFunction(
      () =>
        !document.getElementById("save").disabled &&
        document.getElementById("save").textContent.includes("•"),
    );
    await click("save");
    await clean();
    assert.equal(await fs.readFile(sourcePath, "utf8"), edited);

    // Use the actual Code and Audio editors to repair a partially typed score.
    await page.locator("#source-list").selectOption("assets/audio.json");
    const scoreText = await fs.readFile(
      path.join(checkout, "assets/audio.json"),
      "utf8",
    );
    await page.waitForFunction(
      (s) =>
        window.PixelLibraries.EditorView.findFromDOM(
          document.querySelector(".cm-editor"),
        ).state.sliceDoc() === s,
      scoreText,
    );
    const partialScore = '{"schema":';
    await setCode(partialScore);
    await selectPanel("audio");
    await click("edit-score-source");
    assert.equal(await currentCode(), partialScore);
    await setCode(scoreText);
    await selectPanel("audio");
    assert.equal(await page.locator("#bpm").inputValue(), "144");

    // An unreadable atlas may be replaced in place. Undo restores the original bytes.
    const fixPath = path.join(checkout, "assets/fix.png");
    const goodPng = await fs.readFile(fixPath);
    await fs.writeFile(fixPath, "incomplete PNG");
    await chooseProjectAction("reload");
    await ready();
    await selectPanel("sprites");
    if (await page.locator("#open-atlases").isVisible())
      await click("open-atlases");
    await page.locator("#atlas-select").selectOption("fix");
    const invalidAtlas = page.getByRole("heading", {
      name: "FIX atlas could not be opened",
    });
    await invalidAtlas.waitFor();
    await page.locator("#import-png").setInputFiles({
      name: "fixed.png",
      mimeType: "image/png",
      buffer: goodPng,
    });
    await page.locator("#tile-canvas").waitFor();
    await click("sprite-undo");
    await invalidAtlas.waitFor();
    await click("sprite-redo");
    await page.locator("#tile-canvas").waitFor();
    await click("save");
    await clean();
    assert.deepEqual(await fs.readFile(fixPath), goodPng);

    // A project may configure the same PNG for both layers.
    const configPath = path.join(checkout, "pixelronin.json");
    const config = JSON.parse(await fs.readFile(configPath, "utf8"));
    config.fix = config.sprites;
    await fs.writeFile(configPath, JSON.stringify(config));
    await chooseProjectAction("reload");
    await ready();
    await selectPanel("sprites");
    if (await page.locator("#open-atlases").isVisible())
      await click("open-atlases");
    const shared = await tile();
    await page.locator("#atlas-select").selectOption("fix");
    await page.waitForFunction(
      () => document.getElementById("tile-canvas")?.width === 8,
    );
    await page.locator("#palette button").nth(3).click();
    await dot(page.locator("#tile-canvas"), 0.04, 0.04);
    await page.locator("#sprite-undo:enabled").waitFor();
    await page.locator("#atlas-select").selectOption("sprites");
    await page.waitForFunction(
      () => document.getElementById("tile-canvas")?.width === 16,
    );
    assert.notEqual(await tile(), shared);
    await click("sprite-undo");
    await page.waitForFunction(
      (s) => document.querySelector("#tile-canvas")?.toDataURL() === s,
      shared,
    );

    // Use the view shortcuts, then paint and undo a pixel with the keyboard alone.
    await page.keyboard.press("Meta+1");
    await page.getByRole("textbox", { name: "Source code" }).waitFor();
    await page.keyboard.press("Meta+2");
    const canvas = page.locator("#tile-canvas");
    await page.waitForFunction(
      () => document.activeElement?.id === "tile-canvas",
    );
    await canvas.press("ArrowRight");
    await canvas.press("ArrowDown");
    assert.match(await canvas.getAttribute("aria-label"), /column 2, row 2/);
    const opaque = await canvas.evaluate(
      (c) => c.getContext("2d").getImageData(1, 1, 1, 1).data[3] !== 0,
    );
    await canvas.press(opaque ? "Backspace" : "Space");
    assert.notEqual(await tile(), shared);
    await click("sprite-undo");
    await page.waitForFunction(
      (s) => document.querySelector("#tile-canvas")?.toDataURL() === s,
      shared,
    );

    // Preserve an outside writer and the Studio draft when saving a conflict as a new WDoc.
    await selectPanel("code");
    const outside = edited + "\n/* Separate editor */\n";
    const inside = edited + "\n/* Studio draft */\n";
    await setCode(inside);
    await fs.writeFile(sourcePath, outside);
    await click("save");
    await page.locator("#error-copy:visible").waitFor();
    assert.match(
      await page.locator("#error-detail").innerText(),
      /changed on disk/i,
    );
    selectPath = path.join(folder, "Recovered draft.wdoc");
    await click("error-copy");
    await clean();
    await ready();
    assert.equal(await currentCode(), inside);
    assert.equal(await fs.readFile(sourcePath, "utf8"), outside);
    const recovered = path.join(folder, "Recovered checkout");
    command("open", selectPath, recovered);
    assert.equal(
      await fs.readFile(path.join(recovered, "src/main.c"), "utf8"),
      inside,
    );
    metrics.named_graphics = await verifyGraphics({
      page,
      selectPanel,
      chooseProjectAction,
      ready,
      click,
      clean,
      dot,
      project: selectPath,
      output: folder,
      command,
      viewport,
    });
    assert.deepEqual(errors, []);
    assert.deepEqual(requests, []);
    Object.assign(metrics, {
      status: "PASS",
      engine: engineName,
      viewport,
      app: bundle,
      fixture: project,
      baseline: baseline.sha,
      code: afterCode.sha,
      art: afterArt.sha,
      music: afterMusic.sha,
      chip_hashes: afterMusic.report.chip_sha256,
      offline_requests: requests,
      js_errors: errors,
      sdk_operations: "production Rust bridge",
      native_panels: "substituted by file selections",
      reopened_all_assets: true,
      error_recovery: true,
      edit_during_save_preserved: true,
      external_conflict_fork_verified: true,
      repaired_invalid_score_and_atlas: true,
      shared_atlas_tile_sizes_verified: true,
      keyboard_sprite_editing: true,
      saved_focused_audio_field: true,
      cli_parity: true,
    });
    await fs.writeFile(
      path.join(output, engineName + ".json"),
      JSON.stringify(metrics, null, 2) + "\n",
    );
    console.log(
      engineName + " Studio edit, reopen, play, docs and CLI parity passed",
    );
  } catch (error) {
    console.error(error.message);
    if (page && !page.isClosed()) {
      await page
        .screenshot({ path: path.join(folder, "failure.png") })
        .catch(() => {});
      console.error(
        await page
          .locator("#status")
          .textContent()
          .catch(() => ""),
        await page
          .locator("#error-detail")
          .textContent()
          .catch(() => ""),
        errors,
      );
      for (const f of page.frames().slice(1))
        console.error(
          await f
            .evaluate(() => ({
              transport: document.getElementById("status")?.textContent,
              button: document.getElementById("play")?.textContent,
              events: window.studioEvents,
              active: document.activeElement?.id,
              frame: window.studioTestMachine?.pr_stat(0),
              error: document.getElementById("error")?.textContent,
            }))
            .catch(String),
        );
    }
    throw error;
  } finally {
    backend.stop();
    await browser.close();
  }
}
for (const engine of requested.length ? requested : ["chromium", "webkit"])
  await verify(engine);
