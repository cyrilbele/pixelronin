import assert from "node:assert/strict";
import path from "node:path";

export async function verifyGraphics({
  page,
  selectPanel,
  chooseProjectAction,
  ready,
  click,
  clean,
  dot,
  project,
  output,
  command,
  viewport,
}) {
  const frame = page.locator("#frame-canvas");
  async function select(id, clip, n = 1) {
    await page.locator('[data-resource="' + id + '"]').click();
    if (clip) await page.locator('[data-animation="' + clip + '"]').click();
    const suffix =
      "/" +
      id +
      "/" +
      (clip || "still") +
      "/" +
      String(n).padStart(3, "0") +
      ".png";
    await page.waitForFunction(
      (s) =>
        document.querySelector("#frame-canvas").dataset.framePath?.endsWith(s),
      suffix,
    );
  }
  const pixels = () => frame.evaluate((c) => c.toDataURL());
  await selectPanel("sprites");
  await select("ronin", "idle");
  assert.deepEqual(await frame.evaluate((c) => [c.width, c.height]), [32, 32]);
  await click("animation-play");
  await page.waitForFunction(
    () => document.getElementById("frame-slider").value === "2",
  );
  await click("animation-play");
  await page.setViewportSize({ width: 1600, height: 982 });
  await click("resource-new");
  await page.locator("#resource-name").fill("Temple gate");
  await page.getByRole("radio", { name: "Background", exact: true }).check();
  await page.screenshot({ path: path.join(output, "graphics-drawer.png") });
  await page.setViewportSize(viewport);
  assert(await page.locator("#background-size").isVisible());
  assert(await page.locator("#resource-width").isDisabled());
  await click("resource-submit");
  await select("temple_gate", null);
  assert.deepEqual(
    await frame.evaluate((c) => [c.width, c.height]),
    [320, 224],
  );
  await click("resource-new");
  await page.locator("#resource-name").fill("BG");
  await click("resource-submit");
  await page.getByText("bg is reserved for backgrounds").waitFor();
  await page.locator("#resource-name").fill("Clockwork Tank");
  await page.locator("#resource-width").fill("96");
  await page.locator("#resource-height").fill("48");
  await page.locator("#initial-animation").fill("Warm up");
  await page.locator("#initial-frames").fill("3");
  await click("resource-submit");
  await select("clockwork_tank", "warm_up");
  assert.equal(await page.locator("#frame-slider").getAttribute("max"), "3");
  await click("add-animation");
  await page.locator("#resource-name").fill("Tread roll");
  await page.locator("#new-frame-count").fill("4");
  await page.locator("#new-animation-fps").fill("12");
  await click("resource-submit");
  await page.waitForFunction(
    () =>
      document.querySelector("#frame-canvas").dataset.framePath ===
      "sprites/clockwork_tank/tread_roll/001.png",
  );
  assert.deepEqual(await frame.evaluate((c) => [c.width, c.height]), [96, 48]);
  const empty = await pixels();
  await page.locator('#frame-strip [data-index="2"]').click();
  await dot(frame, 0.82, 0.78);
  const painted = await pixels();
  assert.notEqual(empty, painted);
  await click("frame-undo");
  await page.waitForFunction(
    (v) => document.querySelector("#frame-canvas").toDataURL() === v,
    empty,
  );
  await click("frame-redo");
  await page.waitForFunction(
    (v) => document.querySelector("#frame-canvas").toDataURL() === v,
    painted,
  );
  await page.locator("#frame-slider").fill("1");
  assert.equal(await pixels(), empty);
  await page.locator("#frame-slider").fill("3");
  assert.equal(await pixels(), painted);
  await page.locator("#animation-loop").uncheck();
  await click("animation-play");
  await page.waitForFunction(
    () =>
      document.getElementById("animation-play").textContent === "Play" &&
      document.getElementById("frame-slider").value === "4",
  );
  await click("save");
  await clean();
  await chooseProjectAction("reload");
  await ready();
  await selectPanel("sprites");
  await select("clockwork_tank", "tread_roll");
  await page.locator("#frame-slider").fill("3");
  assert.equal(await pixels(), painted);
  assert.equal(await page.locator("#animation-loop").isChecked(), false);
  const read = command("--project", project, "sprites", "list");
  const tank = read.library.resources.find((r) => r.id === "clockwork_tank");
  assert.equal(tank.animations[0].id, "warm_up");
  assert.equal(tank.animations[0].frames, 3);
  assert.equal(tank.animations[1].frames, 4);
  assert.equal(tank.animations[1].fps, 12);
  command(
    "--project",
    project,
    "sprites",
    "export",
    "clockwork_tank",
    "tread_roll",
    "3",
    "--out",
    path.join(output, "edited-tank-frame.png"),
  );
  command(
    "--project",
    project,
    "sprites",
    "preview",
    "clockwork_tank",
    "tread_roll",
    "--out",
    path.join(output, "tank-preview.png"),
  );
  await select("ronin", "idle");
  await page.setViewportSize({ width: 1600, height: 982 });
  await page.screenshot({ path: path.join(output, "graphics-library.png") });
  await page.setViewportSize(viewport);
  await select("clockwork_tank", "warm_up");
  const beforeShortcut = await pixels();
  const beforeBuild = command("--project", project, "sprites", "list").revision;
  await frame.focus();
  await page.keyboard.press("Meta+Enter");
  await page.waitForFunction(
    () =>
      document.querySelector("#workbench").dataset.view === "game" &&
      document.querySelector("#status").textContent.startsWith("Playing"),
    undefined,
    { timeout: 60000 },
  );
  assert.equal(
    command("--project", project, "sprites", "list").revision,
    beforeBuild,
  );
  await selectPanel("sprites");
  await select("clockwork_tank", "warm_up");
  assert.equal(await pixels(), beforeShortcut);
  command(
    "--project",
    project,
    "sprites",
    "paint",
    "clockwork_tank",
    "warm_up",
    "3",
    "95",
    "47",
    "#d37c48",
  );
  await chooseProjectAction("reload");
  await ready();
  await selectPanel("sprites");
  await select("clockwork_tank", "warm_up");
  await page.locator("#frame-slider").fill("3");
  const bottomRight = () =>
    frame.evaluate((c) =>
      Array.from(c.getContext("2d").getImageData(95, 47, 1, 1).data),
    );
  assert.deepEqual(await bottomRight(), [211, 124, 72, 255]);
  await page.locator("#frame-slider").fill("2");
  assert.deepEqual(await bottomRight(), [0, 0, 0, 0]);
  return {
    whole_frame: [96, 48],
    background: [320, 224],
    frame_edited: 3,
    frames: 4,
    fps: 12,
    independent_frames: true,
    custom_initial_animation: true,
    build_shortcut_preserved_frame: true,
    slider_playback: true,
    reserved_bg_rejected: true,
    undo_redo: true,
    wdoc_reopened: true,
    cli_read_and_export: true,
    cli_paint_visible_after_reload: true,
  };
}
