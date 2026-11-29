import assert from "node:assert/strict";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { createInstrumenter } = require("istanbul-lib-instrument");
const { createCoverageMap } = require("istanbul-lib-coverage");
const esbuild = require("esbuild");

export const root = fileURLToPath(new URL("../../", import.meta.url));
export const data = async (file) => fs.readFile(path.join(root, file));
export const json = async (file) => JSON.parse(await data(file));

export async function harness(output) {
  const summary = createCoverageMap({});
  const sources = new Map();
  const editor = "studio/editor/src/";
  const files = [
    "studio/gamepad.js",
    "studio/runner.js",
    "studio/editor/preview.js",
    ...(await fs.readdir(path.join(root, editor)))
      .filter((s) => s.endsWith(".js"))
      .map((s) => editor + s),
  ];
  for (const name of files) {
    const inst = createInstrumenter({ esModules: true, compact: false });
    const code = inst.instrumentSync((await data(name)).toString(), name);
    sources.set(name, code);
    summary.addFileCoverage(inst.lastFileCoverage());
  }
  const write = async () => {
    const map = Object.fromEntries(
      summary
        .files()
        .map((name) => [name, summary.fileCoverageFor(name).getLineCoverage()]),
    );
    await fs.writeFile(output, JSON.stringify(map));
  };
  const dep = editor + "dependencies.js";
  const bundle = await esbuild.build({
    stdin: {
      contents: sources.get(dep),
      resolveDir: path.join(root, "studio/editor"),
      sourcefile: dep,
    },
    bundle: true,
    write: false,
    format: "iife",
    platform: "browser",
  });
  sources.set(dep, bundle.outputFiles[0].text);
  const chrome =
    process.env.PIXELRONIN_CHROME ||
    (process.platform === "darwin" &&
      (await fs.access(chromium.executablePath()).then(
        () => false,
        () => "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
      )));
  const browser = await chromium.launch({
    headless: true,
    ...(chrome ? { executablePath: chrome } : {}),
  });
  const html = (await data("studio/editor/index.html"))
    .toString()
    .replace(/<script\b[^>]*>[\s\S]*?<\/script>/g, "")
    .replace(/<link[^>]+>/g, "");
  let count = 0;
  return {
    async test(name, modules, setup, check, options = {}) {
      const ctx = await browser.newContext({
        viewport: { width: 1300, height: 900 },
      });
      const errors = [];
      const page = await ctx.newPage();
      page.setDefaultTimeout(7500);
      page.on("pageerror", (e) => errors.push(e.message));
      await ctx.route(/^https?:/, (route) => route.abort());
      try {
        await page.setContent(options.html ?? html);
        if (options.css !== false && options.html === undefined) {
          for (const f of ["theme.css", "composer.css"])
            await page.addStyleTag({
              content: (await data("studio/editor/" + f)).toString(),
            });
        }
        if (setup) await setup(page);
        for (const module of modules) {
          const key = module.includes("/") ? module : editor + module + ".js";
          assert(sources.has(key), key);
          await page.addScriptTag({ content: sources.get(key) });
        }
        let deadline;
        try {
          await Promise.race([
            check(page),
            new Promise((_, reject) => {
              deadline = setTimeout(
                () => reject(Error("Component timed out")),
                60000,
              );
            }),
          ]);
        } finally {
          clearTimeout(deadline);
        }
        assert.deepEqual(
          await page.evaluate(() => window.testErrors || []),
          [],
          name,
        );
        assert.deepEqual(errors, [], name);
        const counters = await page.evaluate(() => window.__coverage__);
        if (counters) summary.merge(counters);
        count++;
        console.log("PASS " + name);
      } catch (error) {
        const state = await page
          .evaluate(() => ({
            status: document.getElementById("status")?.textContent,
            dialog: document
              .querySelector("dialog[open]")
              ?.textContent?.trim()
              .slice(0, 200),
            calls: (window.calls || window.records || [])
              .slice(-6)
              .map((m) => m.method),
            errors: window.testErrors,
          }))
          .catch(() => ({}));
        throw Error(
          name + " · " + error.message + " " + JSON.stringify(state),
          { cause: error },
        );
      } finally {
        await ctx.close();
      }
    },
    async close() {
      await browser.close();
      await write();
      console.log(count + " isolated Studio tests passed");
    },
  };
}

// A panel sees the production DOM with an in-memory document, a recording SDK bridge and no other panels.
export async function panelHost(page, opts = {}) {
  await page.evaluate(
    ({ files = {}, config = {}, response = {}, doc = {} }) => {
      const $ = (id) => document.getElementById(id);
      const originals = new Map(Object.entries(files)),
        edits = new Map();
      const info = {
        version: "v1",
        revision: "r1",
        files: Object.keys(files).map((path) => ({ path })),
        config: {
          id: "fixture",
          title: "Unit fixture",
          sprites: "assets/sprites.png",
          fix: "assets/fix.png",
          ...config,
        },
        ...doc,
      };
      const project = { info, generation: 1, panel: "audio", originals, edits };
      window.calls = [];
      window.testErrors = [];
      function element(tag, text, cls) {
        const n = document.createElement(tag);
        if (text !== undefined) n.textContent = text;
        if (cls) n.className = cls;
        return n;
      }
      const safe =
        (fn) =>
        (...args) => {
          try {
            return Promise.resolve(fn(...args)).catch((e) =>
              window.testErrors.push(String(e.message ?? e)),
            );
          } catch (e) {
            window.testErrors.push(String(e.message ?? e));
          }
        };
      window.Studio = {
        $,
        project,
        panels: {},
        element,
        safe,
        bytes64(a) {
          return btoa(Array.from(a, (n) => String.fromCharCode(n)).join(""));
        },
        encode(s) {
          return this.bytes64(new TextEncoder().encode(s));
        },
        decode(s) {
          return new TextDecoder().decode(
            Uint8Array.from(atob(s), (c) => c.charCodeAt(0)),
          );
        },
        button(text, fn, attrs = {}) {
          const b = element("button", text);
          b.type = "button";
          for (const [key, val] of Object.entries(attrs))
            b.setAttribute(key, val);
          b.onclick = safe(fn);
          return b;
        },
        async file(path) {
          return edits.has(path)
            ? edits.get(path)
            : (originals.get(path) ?? null);
        },
        edit(path, v) {
          if ((originals.get(path) ?? null) === v) edits.delete(path);
          else edits.set(path, v);
        },
        paths() {
          return [...new Set([...originals.keys(), ...edits.keys()])]
            .filter((k) => edits.get(k) !== null)
            .sort();
        },
        status(s) {
          $("status").textContent = s;
        },
        showError(e) {
          window.testErrors.push(e.message || String(e));
        },
        dialogChoice(d) {
          d.showModal();
          return new Promise((resolve) =>
            d.addEventListener("close", () => resolve(d.returnValue), {
              once: true,
            }),
          );
        },
        dirtyChanged() {},
        showPanel: async (name) => {
          project.panel = name;
        },
        auditionGame: async (cmd) => window.calls.push({ method: "game", cmd }),
        async call(method, args = {}) {
          window.calls.push({ method, ...args });
          if (window.unitBridge) return window.unitBridge(method, args);
          if (!(method in response))
            throw Error("Unexpected SDK call: " + method);
          return structuredClone(response[method]);
        },
      };
      Studio.encode = (s) => Studio.bytes64(new TextEncoder().encode(s));
      document.getElementById("workbench").dataset.view = "audio";
    },
    opts,
  );
}

export async function mount(page, name) {
  await page.evaluate(async (name) => {
    const $ = Studio.$;
    $("welcome").hidden = true;
    $("workbench").hidden = false;
    $("workbench").dataset.view = name;
    $("panel-" + name).hidden = false;
    Studio.project.panel = name;
    await Studio.panels[name].show();
  }, name);
}
export const click = (p, id) => p.locator("#" + id).evaluate((n) => n.click());
export const change = (p, id, value) =>
  p.locator("#" + id).evaluate((n, v) => {
    n.value = v;
    n.dispatchEvent(new Event("change", { bubbles: true }));
  }, String(value));
export async function editModel(page, path) {
  return page.evaluate(
    (path) => JSON.parse(Studio.decode(Studio.project.edits.get(path))),
    path,
  );
}
export async function confirmName(p, name) {
  const d = p.locator("dialog[open]");
  await d.locator("input[type=text]").first().fill(name);
  await d.locator("button[type=submit]").click();
  await p.waitForFunction(() => !document.querySelector("dialog.sound-dialog"));
}
export async function drag(p, selector, a, b = a) {
  const el = p.locator(selector);
  await el.scrollIntoViewIfNeeded();
  const rect = await el.boundingBox();
  const point = ([x, y]) => [rect.x + x * rect.width, rect.y + y * rect.height];
  await p.mouse.move(...point(a));
  await p.mouse.down();
  await p.mouse.move(...point(b), { steps: 3 });
  await p.mouse.up();
}
