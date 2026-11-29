import assert from "node:assert/strict";
import {
  panelHost,
  mount,
  click,
  change,
  drag,
  editModel,
} from "./unit-harness.mjs";

async function blank(page, width, height) {
  return page.evaluate(
    ([w, h]) => {
      const canvas = document.createElement("canvas");
      canvas.width = w;
      canvas.height = h;
      return canvas.toDataURL().split(",")[1];
    },
    [width, height],
  );
}
const pixels = (p, id) => p.locator("#" + id).evaluate((c) => c.toDataURL());
const brush = (p, group, name) =>
  p
    .locator("#" + group)
    .getByRole("button", { name, exact: true })
    .click();

export async function tests(t) {
  await t.test(
    "Atlas paint, transforms and undo preserve tile boundaries",
    ["sprites"],
    async (p) => {
      const sprite = await blank(p, 32, 16),
        fix = await blank(p, 8, 8);
      await panelHost(p, {
        files: { "assets/sprites.png": sprite, "assets/fix.png": fix },
      });
    },
    async (p) => {
      await p.evaluate(() => {
        Studio.$("legacy-graphics").hidden = false;
        Studio.$("graphics-workspace").hidden = true;
      });
      await mount(p, "sprites");
      const tile = p.locator("#tile-canvas"),
        original = await pixels(p, "tile-canvas");
      await drag(p, "#tile-canvas", [0.15, 0.25], [0.7, 0.5]);
      const painted = await pixels(p, "tile-canvas");
      assert.notEqual(painted, original);
      await click(p, "tile-copy");
      await click(p, "next-tile");
      assert.equal(await pixels(p, "tile-canvas"), original);
      await click(p, "tile-paste");
      assert.equal(await pixels(p, "tile-canvas"), painted);
      await click(p, "tile-h");
      const flipped = await pixels(p, "tile-canvas");
      assert.notEqual(flipped, painted);
      await p.evaluate(() => Studio.panels.sprites.undo());
      assert.equal(await pixels(p, "tile-canvas"), painted);
      await p.evaluate(() => Studio.panels.sprites.redo());
      assert.equal(await pixels(p, "tile-canvas"), flipped);
      await click(p, "tile-v");
      await change(p, "tile-index", 0);
      await click(p, "tile-grid");
      await brush(p, "paint-tools", "Pick");
      await drag(p, "#tile-canvas", [0.15, 0.25]);
      await brush(p, "paint-tools", "Fill");
      await tile.press("ArrowRight");
      await tile.press("Space");
      await brush(p, "paint-tools", "Erase");
      await tile.press("Delete");
      await p.locator("#palette button").first().click();
      await p.locator("#ink").fill("#aabbcc");
      await click(p, "replace-color");
      await change(p, "atlas-select", "fix");
      await p.waitForFunction(() => Studio.$("tile-canvas")?.width === 8);
      const wrong = Buffer.from("not png");
      await p.locator("#import-png").setInputFiles({
        name: "invalid.png",
        mimeType: "image/png",
        buffer: wrong,
      });
      await p.waitForFunction(() => testErrors.length);
      assert.match(await p.evaluate(() => testErrors.shift()), /PNG/i);
      const valid = Buffer.from(await blank(p, 16, 8), "base64");
      await p.locator("#import-png").setInputFiles({
        name: "fix.png",
        mimeType: "image/png",
        buffer: valid,
      });
      await p.waitForFunction(() => Studio.project.edits.has("assets/fix.png"));
      assert.equal(
        await p.evaluate(() => Studio.project.edits.get("assets/fix.png")),
        valid.toString("base64"),
      );
      await click(p, "next-tile");
      await click(p, "previous-tile");
      await p.evaluate(() => {
        Studio.panels.sprites.leave();
        Studio.panels.sprites.reset();
      });
      assert.equal(await tile.count(), 0);
    },
  );
  await t.test(
    "Named frames maintain independent pixels, timing and resource selection",
    ["resources"],
    async (p) => {
      await panelHost(p);
      const png = await blank(p, 32, 16);
      await p.evaluate((png) => {
        const lib = { resources: [] },
          changes = {};
        function add(id, name, kind, anim, frames, width, height) {
          const r = { name, id, kind, width, height, animations: [] };
          lib.resources.push(r);
          clip(r, anim, frames);
        }
        function clip(r, id, frames) {
          r.animations.push({ name: id, id, frames, loop: true, fps: 12 });
          for (let i = 1; i <= frames; i++)
            changes[
              "sprites/" +
                (r.kind === "background" ? "bg/" : "") +
                r.id +
                "/" +
                id +
                "/" +
                String(i).padStart(3, "0") +
                ".png"
            ] = png;
        }
        add("unit", "Unit", "sprite", "idle", 2, 32, 16);
        window.unitBridge = async (method, { op, png: data }) => {
          if (method !== "spriteOp") throw Error(method);
          const slug = (s) => s.trim().toLowerCase().replace(/ +/g, "_");
          if (op.type === "create") {
            if (slug(op.name) === "bg")
              throw Error("bg is reserved for backgrounds");
            add(
              slug(op.name),
              op.name,
              op.kind,
              op.animation ? slug(op.animation) : "still",
              op.frames ?? 1,
              op.width ?? 320,
              op.height ?? 224,
            );
          }
          if (op.type === "addAnimation")
            clip(
              lib.resources.find((r) => r.id === op.id),
              slug(op.name),
              op.frames,
            );
          if (op.type === "import")
            changes[
              "sprites/" +
                op.id +
                "/" +
                op.animation +
                "/" +
                String(op.frame).padStart(3, "0") +
                ".png"
            ] = data;
          return structuredClone({ library: lib, changes });
        };
        Studio.panels.sprites = {
          show() {
            Studio.status("Atlases");
          },
          flush() {},
          reset() {},
          leave() {},
          undo() {},
          redo() {},
        };
      }, png);
    },
    async (p) => {
      await mount(p, "sprites");
      const canvas = p.locator("#frame-canvas"),
        original = await pixels(p, "frame-canvas");
      assert.deepEqual(
        await canvas.evaluate((c) => [c.width, c.height]),
        [32, 16],
      );
      await p.locator("#frame-slider").fill("2");
      await drag(p, "#frame-canvas", [0.65, 0.2], [0.9, 0.8]);
      const painted = await pixels(p, "frame-canvas");
      assert.notEqual(painted, original);
      await p.evaluate(() => Studio.panels.sprites.undo());
      assert.equal(await pixels(p, "frame-canvas"), original);
      await p.evaluate(() => Studio.panels.sprites.redo());
      assert.equal(await pixels(p, "frame-canvas"), painted);
      await p.locator("#frame-strip button").first().click();
      assert.equal(await pixels(p, "frame-canvas"), original);
      await brush(p, "frame-brushes", "Fill");
      await canvas.press("ArrowDown");
      await canvas.press("Space");
      await brush(p, "frame-brushes", "Eyedropper");
      await canvas.press("Enter");
      await canvas.press("Delete");
      await change(p, "animation-fps", 24);
      await p.locator("#animation-loop").uncheck();
      assert.equal(
        (await editModel(p, "sprites/index.json")).resources[0].animations[0]
          .fps,
        24,
      );
      await click(p, "animation-play");
      await p.waitForFunction(
        () =>
          Studio.$("frame-slider").value === "2" &&
          Studio.$("animation-play").textContent === "Play",
      );
      await p.locator("#resource-query").fill("nowhere");
      assert.equal(await p.locator("[data-resource]").count(), 0);
      await p.locator("#resource-query").fill("");
      await click(p, "resource-new");
      await p.locator("#resource-name").fill("bg");
      await click(p, "resource-submit");
      assert.match(await p.locator("#resource-error").innerText(), /reserved/);
      await p.locator("#resource-name").fill("Night Sky");
      await p.getByRole("radio", { name: "Background", exact: true }).check();
      await click(p, "resource-submit");
      await p.waitForFunction(() => Studio.$("frame-canvas").width === 320);
      assert(await p.locator("#frame-timeline").isHidden());
      await p.locator("[data-resource=unit]").click();
      await p.waitForFunction(() => Studio.$("frame-canvas").width === 32);
      await click(p, "add-animation");
      await p.locator("#resource-name").fill("Run");
      await p.locator("#new-frame-count").fill("3");
      await click(p, "resource-submit");
      await p.waitForFunction(() =>
        Studio.$("frame-canvas").dataset.framePath?.includes("/run/"),
      );
      assert.equal(await p.inputValue("#frame-slider"), "1");
      assert.equal(await p.getAttribute("#frame-slider", "max"), "3");
      const fixed = Buffer.from(await blank(p, 32, 16), "base64");
      await p.locator("#frame-import").setInputFiles({
        name: "fixed.png",
        mimeType: "image/png",
        buffer: fixed,
      });
      await p.waitForFunction(() => calls.some((c) => c.op?.type === "import"));
      await p.evaluate(() => Studio.panels.sprites.flush());
      await click(p, "open-atlases");
      assert.equal(await p.locator("#status").textContent(), "Atlases");
      await click(p, "return-resources");
      await p.waitForFunction(
        () => !!Studio.$("frame-canvas").dataset.framePath,
      );
      await p.evaluate(() => {
        Studio.panels.sprites.leave();
        Studio.panels.sprites.reset();
      });
      assert.equal(await p.locator("#frame-strip button").count(), 0);
    },
  );
}
