import assert from "node:assert/strict";
import { data, click } from "./unit-harness.mjs";
import { audioClock } from "./unit-music.mjs";
export async function tests(t) {
  const kernel = (await data("tests/unit/fixtures/machine.wasm")).toString(
    "base64",
  );
  const html = (await data("studio/index.html"))
    .toString()
    .replace("{{JS}}", "")
    .replace("{{WASM}}", kernel)
    .replace("{{ROM}}", "AQ==");
  await t.test(
    "Standard controller axes and buttons combine across connected pads",
    ["studio/gamepad.js"],
    null,
    async (p) => {
      const masks = await p.evaluate(() => {
        let pads = [];
        Object.defineProperty(navigator, "getGamepads", { value: () => pads });
        const pad = (mapping, axes, press) => ({
          mapping,
          axes,
          buttons: Array.from({ length: 16 }, (_, i) => ({
            pressed: press.includes(i),
          })),
        });
        const empty = pixelroninGamepadMask();
        pads = [
          null,
          pad("custom", [-1, 1], [9]),
          pad("standard", [-0.8, 0], [0, 9]),
          pad("standard", [0, 0.7], [1, 14]),
        ];
        const mixed = pixelroninGamepadMask();
        pads = [pad("standard", [0.41, -0.41], [2, 3, 12, 13, 15])];
        return [empty, mixed, pixelroninGamepadMask()];
      });
      assert.deepEqual(masks, [0, 4 | 16 | 256 | 2 | 32, 8 | 1 | 64 | 128 | 2]);
    },
    { html },
  );
  await t.test(
    "Player steps a deterministic cartridge, applies input and validates replay imports",
    ["studio/runner.js"],
    async (p) => {
      await audioClock(p);
      await p.evaluate(() => {
        window.pixelroninGamepadMask = () => 0;
        window.requestAnimationFrame = (fn) => {
          window.stepClock = fn;
          return 1;
        };
        HTMLAnchorElement.prototype.click = function () {
          window.exportName = this.download;
        };
        window.pixel = () => [
          ...document
            .querySelector("#canvas")
            .getContext("2d")
            .getImageData(0, 0, 1, 1).data,
        ];
      });
    },
    async (p) => {
      const wait = (fn) => p.waitForFunction(fn, null, { polling: 10 });
      await wait(
        () => document.querySelector("#status").textContent === "Ready to play",
      );
      assert.equal(await p.title(), "Unit Cartridge · PixelRonin");
      await p.locator("#canvas").focus();
      await p.keyboard.down("z");
      await p.evaluate(() => stepClock(20));
      await p.keyboard.up("z");
      assert.equal(await p.evaluate(() => pixel()[0]), 16);
      assert.equal(await p.evaluate(() => buffers[0].left), -1234 / 32768);
      await click(p, "mute");
      assert.equal(await p.getAttribute("#mute", "aria-pressed"), "true");
      await click(p, "mute");
      await p.keyboard.press("p");
      assert.equal(await p.textContent("#status"), "Paused");
      await click(p, "export");
      assert.equal(await p.evaluate(() => exportName), "unit.zip");
      const send = async (id, name, bytes) =>
        p.locator("#" + id).setInputFiles({
          name,
          mimeType: "application/octet-stream",
          buffer: Buffer.from(bytes),
        });
      await send(
        "replay",
        "bad.json",
        JSON.stringify({ schema: 1, events: [{ frame: 0, buttons: 3 }] }),
      );
      await wait(() =>
        document
          .querySelector("#error")
          .textContent.includes("Invalid replay event"),
      );
      await send(
        "replay",
        "ok.json",
        JSON.stringify({
          schema: 1,
          events: [
            { frame: 1, buttons: 32 },
            { frame: 2, buttons: 8 },
          ],
        }),
      );
      await wait(
        () =>
          document.querySelector("#status").textContent === "Playing replay",
      );
      await p.evaluate(() => stepClock(50));
      assert.equal(await p.evaluate(() => pixel()[0]), 32);
      await p.evaluate(() => stepClock(68));
      assert.equal(await p.evaluate(() => pixel()[0]), 8);
      await p.evaluate(() => window.dispatchEvent(new Event("blur")));
      assert.equal(await p.textContent("#status"), "Paused");
      await send("import", "bad.zip", [0]);
      await wait(() =>
        document
          .querySelector("#error")
          .textContent.includes("empty test package"),
      );
      assert.equal(await p.textContent("#title"), "Unit Cartridge");
      await send("import", "ok.zip", [2]);
      await wait(
        () => document.querySelector("#status").textContent === "Ready to play",
      );
      await click(p, "reset");
      await wait(() => !document.querySelector("#play").disabled);
      await p.evaluate(() => {
        document.body.dataset.studio = "ready";
        document.getElementById("canvas").click();
        window.dispatchEvent(new Event("blur"));
      });
      assert.equal(await p.textContent("#status"), "Playing");
    },
    { html },
  );
  await t.test(
    "Embedded player bridge reports the transport state and accepts parent commands",
    ["studio/editor/preview.js"],
    async (p) => {
      await p.evaluate(() => {
        document.body.dataset.studio = "play";
        window.events = [];
        window.resetCount = 0;
        const q = (id) => document.getElementById(id);
        q("play").onclick = () => {
          const playing = document.body.classList.toggle("playing");
          q("status").textContent = playing ? "Playing" : "Paused";
        };
        q("mute").onclick = () =>
          q("mute").setAttribute("aria-pressed", "true");
        q("reset").disabled = false;
        q("reset").onclick = () => resetCount++;
        window.addEventListener("message", (e) => events.push(e.data));
      });
    },
    async (p) => {
      await p.evaluate(() => {
        document.getElementById("play").disabled = false;
        window.dispatchEvent(new Event("pixelronin-loaded"));
      });
      const wait = (fn) => p.waitForFunction(fn, null, { polling: 10 });
      await wait(() => events.some((e) => e.pixelronin === "ready"));
      await p.evaluate(() => {
        for (const k of ["pause", "togglePlay", "sound", "reset", "focus"])
          window.dispatchEvent(
            new MessageEvent("message", {
              source: window,
              data: { pixelronin: k },
            }),
          );
      });
      await wait(() => events.some((e) => e.muted && e.playing));
      assert.equal(await p.evaluate(() => resetCount), 1);
      assert.equal(await p.evaluate(() => document.activeElement.id), "canvas");
    },
    { html },
  );
}
