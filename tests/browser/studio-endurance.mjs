import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { chromium, webkit } from "playwright-core";
import { studioBackend } from "./studio-backend.mjs";

const [bundle, destination, duration, engine = "chromium"] =
    process.argv.slice(2),
  minutes = Number(duration);
if (
  !destination ||
  !Number.isFinite(minutes) ||
  minutes < 0 ||
  minutes > 180 ||
  !["chromium", "webkit"].includes(engine)
)
  throw Error(
    "node studio-endurance.mjs APP NEW_OUTPUT_DIRECTORY MINUTES [chromium|webkit]",
  );
const resources = path.resolve(bundle, "Contents/Resources"),
  cli = path.join(resources, "SDK/bin/pixelronin");
const out = path.resolve(destination);
await fs.mkdir(out, { recursive: true });
const fixture = path.join(out, "Fixture"),
  project = path.join(out, "Studio endurance.wdoc");
const env = {
  PATH: "/usr/bin:/bin",
  HOME: process.env.HOME,
  TMPDIR: process.env.TMPDIR,
  LC_ALL: "C",
};
execFileSync(cli, ["new", fixture], { env, stdio: "ignore" });
await fs.copyFile(
  path.join(fixture, "game.wdoc"),
  project,
  fs.constants.COPYFILE_EXCL,
);
const backend = studioBackend(cli, path.join(out, "Cache"), env);
const chrome =
  process.env.PIXELRONIN_CHROME ||
  (await fs.access(chromium.executablePath()).then(
    () => undefined,
    () => "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  ));
const browser = await (engine === "webkit"
  ? webkit.launch({ headless: true })
  : chromium.launch({
      headless: true,
      executablePath: chrome,
      args: [
        "--autoplay-policy=no-user-gesture-required",
        "--disable-background-timer-throttling",
        "--disable-renderer-backgrounding",
        "--disable-backgrounding-occluded-windows",
      ],
    }));
const start = new Date(),
  report = {
    engine: engine === "chromium" ? "Chromium" : "WebKit",
    browser_version: browser.version(),
    start_utc: start.toISOString(),
    cli_sha256: createHash("sha256")
      .update(await fs.readFile(cli))
      .digest("hex"),
  };
try {
  const context = await browser.newContext({
    offline: engine === "chromium",
    viewport: { width: 1210, height: 800 },
  });
  await context.route(/^https?:/, (route) =>
    route.abort("internetdisconnected"),
  );
  const page = await context.newPage();
  const remote = [],
    errors = [];
  page.on("request", (r) => {
    if (/^https?:/.test(r.url())) remote.push(r.url());
  });
  page.on("pageerror", (e) => errors.push(e.message));
  let finish, fail;
  const done = new Promise((resolve, reject) => {
    finish = resolve;
    fail = reject;
  });
  await page.exposeBinding("studioEnduranceSdk", async ({ frame }, request) => {
    assert.equal(frame, page.mainFrame());
    if (request.method === "edited") return true;
    if (request.method === "recent") return [project];
    if (request.method === "boot")
      return backend.request({ method: "open", path: project });
    const reply = await backend.request(request);
    if (reply?.html)
      reply.html = reply.html.replace(
        "<head>",
        "<head><script>window.probeMinutes=" +
          minutes +
          ";\n" +
          probe +
          "</script>",
      );
    return reply;
  });
  await page.exposeBinding("studioEnduranceEvent", async ({ frame }, data) => {
    if (frame !== page.mainFrame()) return;
    if (data.event === "pass" || data.event === "fail") {
      finish(data);
      return;
    }
    if (data.event === "log") {
      console.log(data.message);
      await fs.appendFile(
        path.join(out, "progress.log"),
        new Date().toISOString() + " " + data.message + "\n",
      );
    }
    if (data.event === "snapshot")
      await page.screenshot({ path: path.join(out, data.name + ".png") });
    if (data.event === "playGesture")
      await page.frameLocator("#game-frame").locator("#canvas").click();
  });
  const probe = await fs.readFile(
    fileURLToPath(new URL("../studio/native.js", import.meta.url)),
    "utf8",
  );
  await page.addInitScript({
    content:
      "window.probeMinutes=" +
      JSON.stringify(minutes) +
      ";\nif(window===top)window.webkit={messageHandlers:{studio:{postMessage:value=>window.studioEnduranceSdk(value)},probe:{postMessage:value=>window.studioEnduranceEvent(value)}}};\n" +
      probe,
  });
  await page.goto(
    pathToFileURL(path.join(resources, "Editor/index.html")).href,
  );
  const timeout = setTimeout(
    () => fail(Error("Studio endurance timed out")),
    (minutes * 60 + 140) * 1000,
  );
  let result;
  try {
    result = await done;
  } finally {
    clearTimeout(timeout);
  }
  Object.assign(report, result, {
    status: result.event === "pass" ? "PASS" : "FAIL",
    end_utc: new Date().toISOString(),
    elapsed_seconds: (Date.now() - start) / 1000,
    external_requests: remote,
    browser_errors: errors,
  });
  await fs.writeFile(
    path.join(out, "endurance.json"),
    JSON.stringify(report, null, 2) + "\n",
  );
  assert.equal(result.event, "pass", result.error);
  assert.deepEqual(errors, []);
  assert.deepEqual(remote, []);
  console.log("Studio endurance passed · " + report.total_frames + " frames");
} finally {
  backend.stop();
  await browser.close();
}
