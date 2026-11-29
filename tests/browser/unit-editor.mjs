import assert from "node:assert/strict";
import { panelHost, mount, click } from "./unit-harness.mjs";

export async function tests(t) {
  await t.test(
    "Document controller preserves edits that arrive during an outstanding save",
    ["app"],
    async (p) => {
      await p.evaluate(() => {
        window.records = [];
        window.bridgeMode = "ok";
        window.info = {
          revision: "abc",
          version: "1",
          config: { title: "Test" },
          files: [{ path: "src/main.c" }],
        };
        window.webkit = {
          messageHandlers: {
            studio: {
              postMessage: async (m) => {
                records.push(m);
                if (m.method === "boot") return info;
                if (m.method === "read") return { content: btoa("old") };
                if (m.method === "save") {
                  if (window.bridgeMode === "delay")
                    await new Promise((r) => (window.releaseSave = r));
                  return { ...info, version: "2" };
                }
                if (m.method === "build") {
                  if (window.bridgeMode === "fail")
                    throw Error("src/main.c:3:5: invalid type");
                  return {
                    html: "<p>fixture</p>",
                    sha256: "0123456789abcdef",
                    revision: "abc",
                    cache_hit: false,
                  };
                }
                if (
                  ["chooseCopy", "chooseOpen", "chooseNew", "reload"].includes(
                    m.method,
                  )
                )
                  return info;
                return null;
              },
            },
          },
        };
        // The document controller owns the frame and transport, while the player has its own unit.
        const create = document.createElement.bind(document);
        document.createElement = (tag, ...rest) => {
          if (tag !== "iframe") return create(tag, ...rest);
          const transport = create("div");
          transport.contentWindow = window;
          return transport;
        };
        window.pixelroninGamepadMask = () => 0;
      });
    },
    async (p) => {
      await p.evaluate(() => {
        window.hits = [];
        for (const name of ["manual", "audio", "code", "sprites"])
          Studio.panels[name] = {
            show() {
              hits.push(name);
            },
            pendingNumber: () => false,
            focus() {},
            stop() {},
            leave() {},
            reset() {},
            flush() {},
            add() {
              hits.push("add");
            },
            undo() {
              hits.push("undo");
            },
            redo() {
              hits.push("redo");
            },
            find() {
              hits.push("find");
            },
            locate(...a) {
              hits.push(a);
            },
          };
        window.dispatchEvent(new Event("DOMContentLoaded"));
      });
      await p.waitForFunction(() => Studio.project.info);
      assert.equal(
        await p.evaluate(
          () => Studio.decode(Studio.encode("日本 🥁".repeat(1500))).length,
        ),
        "日本 🥁".repeat(1500).length,
      );
      await p.evaluate(async () => {
        await Studio.file("src/main.c");
        Studio.edit("src/main.c", btoa("first"));
        window.bridgeMode = "delay";
        window.saving = Studio.command("save");
      });
      await p.waitForFunction(() => window.releaseSave);
      await p.evaluate(async () => {
        Studio.edit("src/main.c", btoa("second"));
        window.releaseSave();
        await window.saving;
      });
      assert.equal(
        await p.evaluate(() => atob(Studio.project.edits.get("src/main.c"))),
        "second",
      );
      await p.evaluate(async () => {
        window.bridgeMode = "ok";
        await Studio.command("save");
      });
      await p.evaluate(() => Studio.command("docs"));
      await p.evaluate(() => Studio.auditionGame([64]));
      assert.equal(await p.getAttribute("#workbench", "data-view"), "game");
      await p.evaluate(() => {
        const source = Studio.$("game-frame").contentWindow;
        for (const data of [
          { pixelronin: "ready" },
          { pixelronin: "transport", playing: true, status: "Playing" },
          {
            pixelronin: "transport",
            playing: false,
            muted: true,
            status: "Paused",
          },
        ])
          window.dispatchEvent(new MessageEvent("message", { source, data }));
      });
      assert.equal(await p.getAttribute("#game-sound", "aria-pressed"), "true");
      await p.evaluate(async () => {
        await Studio.command("preview");
        await Studio.command("newSource");
        await Studio.command("undo");
        await Studio.command("redo");
        await Studio.command("find");
        window.bridgeMode = "fail";
        await Studio.command("play");
      });
      await p.locator(".diagnostic").evaluate((n) => n.click());
      assert.deepEqual(await p.evaluate(() => hits.at(-1)), [
        "src/main.c",
        3,
        5,
      ]);
      await p.evaluate(async () => {
        for (const name of ["reload", "open", "new"])
          await Studio.command(name);
        Studio.edit("src/main.c", btoa("unsaved conflict resolution"));
        Studio.safe(() => {
          throw Error("project changed on disk");
        })();
      });
      assert.equal(
        await p.locator("#error-detail").innerText(),
        "project changed on disk",
      );
      assert.equal(await p.locator("#error-copy").isHidden(), false);
      await p.locator("#error-copy").click();
      await p.waitForFunction(() =>
        records.some((r) => r.method === "chooseCopy"),
      );
      assert.equal(
        await p.evaluate(() =>
          atob(
            records.find((r) => r.method === "chooseCopy").changes[
              "src/main.c"
            ],
          ),
        ),
        "unsaved conflict resolution",
      );
      await click(p, "project-menu");
      assert.equal(
        await p.getAttribute("#project-menu", "aria-expanded"),
        "true",
      );
      await p.keyboard.press("Escape");
      assert.equal(
        await p.getAttribute("#project-menu", "aria-expanded"),
        "false",
      );
    },
  );
  await t.test(
    "Code panel maintains document selection and validates new file names",
    ["dependencies", "code"],
    (p) =>
      panelHost(p, {
        files: {
          "src/main.c": Buffer.from("int a;\r\nint b;").toString("base64"),
          "assets/audio.json": "e30=",
        },
      }),
    async (p) => {
      await mount(p, "code");
      await p.evaluate(() => Studio.panels.code.locate("src/main.c", 999, 999));
      assert.match(await p.locator("#code-position").innerText(), /Line 2/);
      await p.keyboard.type(" // unit");
      assert.match(
        await p.evaluate(() =>
          Studio.decode(Studio.project.edits.get("src/main.c")),
        ),
        /unit/,
      );
      await p.evaluate(() => Studio.panels.code.undo());
      await p.evaluate(() => Studio.panels.code.redo());
      await p.evaluate(() => Studio.panels.code.find());
      assert.equal(await p.locator(".cm-search").count(), 1);
      await p.evaluate(() => {
        window.adding = Studio.panels.code.add();
      });
      await p.locator("#new-path").fill("src/Main.C");
      await p.locator("#file-dialog button[value=add]").click();
      assert(await p.locator("#file-dialog").isVisible());
      await p.locator("#new-path").fill("include/game.h");
      await p.locator("#file-dialog button[value=add]").click();
      await p.evaluate(() => window.adding);
      assert.equal(
        await p.evaluate(() =>
          Studio.decode(Studio.project.edits.get("include/game.h")),
        ),
        "#pragma once\n",
      );
      await p.evaluate(async () => {
        await Studio.panels.code.locate("assets/audio.json", 1, 1);
        Studio.edit("assets/audio.json", btoa('{"bpm":96}'));
        await Studio.panels.code.show();
      });
      assert.match(await p.locator("#code-input").innerText(), /96/);
      await p.evaluate(() => Studio.panels.code.reset());
      assert.equal(await p.locator(".cm-editor").count(), 0);
    },
  );
  await t.test(
    "Manual follows search results to fenced code and ignores a superseded search",
    ["dependencies", "manual"],
    async (p) => {
      await panelHost(p);
      await p.evaluate(() => {
        const pages = [
          { id: "studio", title: "Studio" },
          { id: "music", title: "Music" },
        ];
        window.unitBridge = async (m, a) => {
          if (m === "manual") return pages;
          if (m === "search") {
            if (a.query === "first")
              await new Promise((r) => (window.release = r));
            return a.query === "missing"
              ? []
              : [{ ...pages[1], line: 6, excerpt: a.query }];
          }
          return {
            ...pages.find((x) => x.id === a.id),
            markdown:
              "# " +
              a.id +
              "\n\n## Notes\n\n```c\npr_song_play(64);\n```\n\n[Notes](#notes) [Else](unlisted.md) [Studio](studio.md)",
          };
        };
      });
    },
    async (p) => {
      await mount(p, "manual");
      const query = p.locator("#manual-query");
      await query.fill("first");
      await p.waitForFunction(() => window.release);
      await query.fill("music");
      await query.press("Enter");
      await p.waitForFunction(
        () => !!document.querySelector("#manual-page .match"),
      );
      assert.match(
        await p.locator("#manual-page .match").innerText(),
        /pr_song/,
      );
      await p.evaluate(() => window.release());
      await query.press("ArrowDown");
      assert.equal(await p.locator("#manual-results button").count(), 1);
      await p.locator("#manual-page a[href='#notes']").click();
      assert.equal(await p.locator(".match").innerText(), "Notes");
      await p.locator("#manual-page a[href='unlisted.md']").click();
      assert.match(await p.locator("#status").innerText(), /unlisted.md/);
      await query.fill("missing");
      await query.press("Enter");
      assert.equal(await p.locator("#manual-results button").count(), 0);
      await p.evaluate(() => Studio.panels.manual.find());
      assert.equal(
        await p.evaluate(() => document.activeElement.id),
        "manual-query",
      );
    },
  );
}
