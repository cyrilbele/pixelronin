"use strict";
(() => {
  if (window.studioProbeInstalled) return;
  window.studioProbeInstalled = true;
  if (window !== window.top) {
    const documentStarted = performance.timeOrigin;
    let machine,
      peak = 0,
      buffers = 0,
      instance = 0;
    // Keep the long test silent at the speakers while measuring actual PCM buffers.
    if (window.probeMinutes > 0) {
      const connect = AudioBufferSourceNode.prototype.connect,
        sinks = new WeakMap();
      AudioBufferSourceNode.prototype.connect = function (dest, ...args) {
        if (dest === this.context.destination) {
          if (!sinks.has(this.context)) {
            const gain = this.context.createGain();
            gain.gain.value = 0;
            gain.connect(dest);
            sinks.set(this.context, gain);
          }
          return connect.call(this, sinks.get(this.context), ...args);
        }
        return connect.call(this, dest, ...args);
      };
    }
    const instantiate = WebAssembly.instantiate;
    WebAssembly.instantiate = async function (...args) {
      const value = await instantiate.call(this, ...args);
      machine = (value.instance || value).exports;
      instance++;
      return value;
    };
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...args) {
      buffers++;
      const samples = this.buffer?.getChannelData(0);
      if (samples)
        for (let i = 0; i < samples.length; i += 5)
          peak = Math.max(peak, Math.abs(samples[i]));
      return start.apply(this, args);
    };
    window.addEventListener("message", (event) => {
      if (event.source !== parent) return;
      if (event.data?.probe === "input") {
        if (document.hidden) return;
        const canvas = document.getElementById("canvas");
        for (const type of ["keydown", "keyup"])
          canvas.dispatchEvent(
            new KeyboardEvent(type, {
              key: "Enter",
              code: "Enter",
              bubbles: true,
            }),
          );
        return;
      }
      if (event.data?.probe !== "read") return;
      const sample = machine
        ? {
            frame: machine.pr_stat(0),
            peak,
            buffers,
            instance,
            bytes: machine.memory.buffer.byteLength,
            document_started_ms: documentStarted,
            visibility: document.visibilityState,
            status: document.getElementById("status")?.textContent,
            error: document.getElementById("error")?.textContent,
          }
        : { frame: 0, peak, buffers };
      if (event.data.sprite && machine) {
        const view = document.getElementById("canvas").getContext("2d");
        // The source edit in run() places the 32 × 32 title pose at (213, 146).
        const region = (x, y, w, h) =>
          String.fromCharCode(...view.getImageData(x, y, w, h).data);
        sample.crown = region(213, 146, 32, 12);
        sample.scarf = region(216, 160, 12, 6);
      }
      parent.postMessage({ probe: "sample", sample }, "*");
    });
    return;
  }
  const send = (event, extra = {}) =>
    window.webkit.messageHandlers.probe.postMessage({ event, ...extra });
  const $ = (id) => document.getElementById(id);
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const assert = (check, msg) => {
    if (!check) throw Error(msg);
  };
  const failures = [],
    samples = [];
  addEventListener("error", (e) => failures.push(e.message || String(e.error)));
  addEventListener("unhandledrejection", (e) =>
    failures.push(String(e.reason)),
  );
  function change(id, value) {
    const ctrl = $(id);
    ctrl.value = value;
    ctrl.dispatchEvent(new Event("change", { bubbles: true }));
  }
  async function until(fn, label, ms = 12000) {
    const end = performance.now() + ms;
    while (performance.now() < end) {
      const value = await fn();
      if (value) return value;
      if ($("error-dialog")?.open) throw Error($("error-detail").textContent);
      await sleep(60);
    }
    throw Error(
      "Timed out waiting for " +
        label +
        " · " +
        $("status")?.textContent +
        " · " +
        $("build-output")?.textContent +
        " · " +
        failures.join(" / "),
    );
  }
  async function panel(name, ready) {
    document.querySelector("[data-panel='" + name + "']").click();
    if (name === "audio" && ready === "bpm") {
      await until(
        () => $("sound-classic") || !$("classic-audio").hidden,
        "the audio workspace",
      );
      if ($("sound-classic") && !$("sound-studio").hidden)
        $("sound-classic").click();
    }
    await until(
      () => $("workbench").dataset.view === name && (!ready || $(ready)),
      "the " + name + " panel",
    );
  }
  const shot = async (name) => {
    await sleep(160);
    send("snapshot", { name });
    await sleep(110);
  };
  let peek = null;
  addEventListener("message", (e) => {
    if (
      e.source === $("game-frame")?.contentWindow &&
      e.data?.probe === "sample"
    )
      peek = e.data.sample;
  });
  async function sample(sprite = false) {
    peek = null;
    return until(() => {
      if (peek) return peek;
      $("game-frame")?.contentWindow.postMessage(
        { probe: "read", sprite },
        "*",
      );
      return false;
    }, "emulator counters");
  }
  async function checkTitleAnimation() {
    const crowns = new Set(),
      scarves = new Set(),
      frames = new Set();
    const start = performance.now();
    let first, last;
    do {
      const value = await sample(true);
      assert(value.crown && value.scarf, "Could not read the game canvas");
      first ??= value.frame;
      last = value.frame;
      frames.add(last);
      crowns.add(value.crown);
      scarves.add(value.scarf);
    } while (last - first < 40 && performance.now() - start < 8000);
    const result = {
      frames_sampled: frames.size,
      first_frame: first,
      last_frame: last,
      crown_variants: crowns.size,
      scarf_poses: scarves.size,
    };
    assert(
      last - first >= 40 &&
        frames.size >= 4 &&
        crowns.size === 1 &&
        scarves.size === 2,
      "Unexpected animation on the game canvas: " + JSON.stringify(result),
    );
    return result;
  }
  async function nativeEdited(expected) {
    let observed;
    const receive = (e) => {
      observed = e.detail;
    };
    window.addEventListener("studio-probe-edited", receive);
    try {
      await until(() => {
        if (observed === expected) return true;
        send("documentEdited");
        return false;
      }, "the Mac document-edited indicator");
    } finally {
      window.removeEventListener("studio-probe-edited", receive);
    }
  }
  async function resumedSample(before) {
    const deadline = performance.now() + 15000;
    let after;
    do {
      await sleep(150);
      after = await sample();
      if (
        after.visibility === "visible" &&
        after.status === "Paused" &&
        $("game-play").textContent === "Play"
      ) {
        $("game-play").click();
      }
      if (
        after.visibility === "visible" &&
        after.frame >= before.frame + 15 &&
        after.buffers > before.buffers
      ) {
        assert(
          after.document_started_ms === before.document_started_ms,
          "The native window lost the cartridge document on restore",
        );
        return after;
      }
    } while (performance.now() < deadline);
    throw Error(
      "Game or audio did not resume in the visible Mac window: " +
        JSON.stringify(after),
    );
  }
  async function run() {
    await until(
      () => $("source-list")?.value === "src/main.c" && !$("build").disabled,
      "opening the WDoc",
    );
    send("log", { message: "Opened the WDoc in Studio" });
    const initialTitle = $("project-name").textContent;
    if (window.probeMacWindow) {
      await panel("audio", "sound-new");
      await shot("music-library");
      $("sound-tab-effects").click();
      await until(() => $("cut-start_ms"), "the editable PCM waveform");
      await shot("effect-library");
      $("sound-tab-music").click();
      await panel("audio", "bpm");
      const bpm = $("bpm");
      const original = bpm.value;
      bpm.focus();
      bpm.value = "141";
      bpm.dispatchEvent(new Event("input", { bubbles: true }));
      await nativeEdited(true);
      bpm.value = original;
      bpm.dispatchEvent(new Event("input", { bubbles: true }));
      await nativeEdited(false);
      await panel("code", "code-input");
    }
    const code = () =>
      window.PixelLibraries.EditorView.findFromDOM(
        $("code-input").querySelector(".cm-editor"),
      );
    const marker = "game_x = 227;",
      replacement = "game_x = 213;";
    const cursor = code().state.doc.toString().indexOf(marker);
    assert(cursor >= 0, "test project must be a fresh Ronin Dodge WDoc");
    code().dispatch({
      selection: { anchor: cursor, head: cursor + marker.length },
      scrollIntoView: true,
    });
    code().focus();
    assert(
      document.execCommand("insertText", false, replacement),
      "could not type in the source editor",
    );
    await until(
      () => code().state.doc.toString().includes(replacement),
      "code edit",
    );
    const pickup = "sprites/gold_seal/idle/001.png";
    async function openPickup() {
      await panel("sprites", "resource-list");
      const item = await until(
        () => document.querySelector('[data-resource="gold_seal"]'),
        "the gold seal",
      );
      item.click();
      await until(
        () => $("frame-canvas").dataset.framePath === pickup,
        "the whole pickup frame",
      );
    }
    await openPickup();
    const tileImage = () => $("frame-canvas").toDataURL();
    const originalTile = tileImage();
    $("frame-canvas").dispatchEvent(
      new KeyboardEvent("keydown", { key: " ", bubbles: true }),
    );
    await until(() => tileImage() !== originalTile, "a real sprite edit");
    const editedTile = tileImage();
    await shot("sprites");
    await panel("audio", "bpm");
    change("bpm", Number($("bpm").value) === 132 ? 133 : 132);
    if (!$("music-enabled").checked) $("music-enabled").click();
    await until(() => $("music-enabled").checked, "music enabled");
    change("step-note", 71);
    await shot("audio");
    $("audio-effects").click();
    await until(() => $("fx-duration"), "sound effect editor");
    const decay = $("fx-duration");
    decay.focus();
    decay.value = "210";
    decay.dispatchEvent(new Event("input", { bubbles: true }));
    await window.pixelroninCommand("save");
    assert(
      !$("save").textContent.includes("•"),
      "project still dirty after Save",
    );
    await window.pixelroninCommand("reload");
    assert(
      code().state.doc.toString().includes(replacement),
      "code edit missing after reload",
    );
    await openPickup();
    assert(tileImage() === editedTile, "tile pixels changed when reopened");
    await panel("audio", "bpm");
    assert(
      ["132", "133"].includes($("bpm").value) && $("step-note").value === "71",
      "score changed when reopened",
    );
    $("audio-effects").click();
    assert(
      $("fx-duration").value === "210",
      "Save missed the focused sound-effect decay field",
    );
    $("audio-music").click();
    await window.pixelroninCommand("docs");
    $("manual-query").value = "palette transparency";
    $("manual-query").dispatchEvent(new Event("input", { bubbles: true }));
    await until(
      () => $("manual-results").querySelector("button small"),
      "offline search hits",
    );
    $("manual-results").querySelector("button").click();
    await until(
      () => $("manual-page").querySelector(".match"),
      "jump to manual passage",
    );
    const graphicFunction = "pr_background_scroll_x";
    $("manual-query").value = graphicFunction;
    $("manual-query").dispatchEvent(new Event("input", { bubbles: true }));
    await until(
      () =>
        $("manual-results")
          .querySelector("button[data-id='graphics'] small")
          ?.textContent.includes(graphicFunction),
      "named graphics search result",
    );
    $("manual-results").querySelector("button[data-id='graphics']").click();
    await until(
      () =>
        $("manual-page")
          .querySelector(".match")
          ?.textContent.includes(graphicFunction),
      "highlighted C scrolling example",
    );
    await shot("manual");
    await panel("code", "code-input");
    await window.pixelroninCommand("play");
    await until(() => $("game-frame"), "playable iframe", 30000);
    await until(
      () => $("cartridge-info").textContent.includes("Playing"),
      "game auto-start",
    );
    await send("playGesture");
    let first = await sample();
    for (let i = 0; i < 20 && (first.frame < 65 || first.peak === 0); i++) {
      await sleep(150);
      first = await sample();
    }
    assert(
      first.frame >= 65 && first.peak > 0,
      "expected running game with audible music: " + JSON.stringify(first),
    );
    const titleAnimation = await checkTitleAnimation();
    await shot("code");
    await panel("game");
    await shot("game");
    let windowRestored = null;
    if (window.probeMacWindow) {
      const before = await sample();
      let restored = false;
      window.addEventListener(
        "studio-probe-restored",
        () => {
          restored = true;
        },
        { once: true },
      );
      send("windowCycle");
      await until(() => restored, "restoring the Mac window");
      const after = await resumedSample(before);
      windowRestored = {
        frame_before: before.frame,
        frame_after: after.frame,
        buffers_before: before.buffers,
        buffers_after: after.buffers,
      };
      send("hideWindow");
      const hideDeadline = performance.now() + 12000;
      let hidden;
      do {
        await sleep(120);
        hidden = await sample();
      } while (
        hidden.visibility !== "hidden" &&
        performance.now() < hideDeadline
      );
      assert(
        hidden.visibility === "hidden" && hidden.status === "Paused",
        "Hiding the Mac window should pause playback",
      );
      send("resumeWindow");
      const visible = await resumedSample(hidden);
      windowRestored.hidden_frame = hidden.frame;
      windowRestored.shown_frame = visible.frame;
    }
    send("log", {
      message:
        "Verified code, sprite and music edits after reopening, manual search, and live cartridge playback",
    });
    const start = performance.now(),
      end = start + window.probeMinutes * 60000;
    let last = first,
      sessions = 1,
      finishedFrames = 0,
      finishedBuffers = 0,
      editorChecks = 0,
      nativeRestores = 0;
    while (performance.now() < end) {
      await sleep(Math.min(30000, end - performance.now()));
      let value = await sample();
      if (window.probeMacWindow) {
        send("observation", {
          elapsed: Math.round((performance.now() - start) / 1000),
          value,
          previous: last,
          player_sessions: sessions,
        });
        if (value.visibility === "hidden") {
          assert(value.status === "Paused", "Hidden Mac game should be paused");
          send("resumeWindow");
          value = await resumedSample(value);
          nativeRestores++;
        }
      }
      assert(
        value.frame > last.frame &&
          value.buffers > last.buffers &&
          !value.error,
        "Playback did not advance from " +
          JSON.stringify(last) +
          " to " +
          JSON.stringify(value),
      );
      assert(value.bytes === first.bytes, "emulator memory size changed");
      samples.push({
        elapsed: Math.round((performance.now() - start) / 1000),
        ...value,
      });
      last = value;
      if (samples.length % 2 === 0)
        $("game-frame").contentWindow.postMessage({ probe: "input" }, "*");
      if (samples.length % 10 === 0)
        send("log", {
          message:
            "Playback running · " +
            (finishedFrames + value.frame) +
            " frames · " +
            samples.at(-1).elapsed +
            " s",
        });
      if (samples.length % 30 === 0 && end - performance.now() > 15000) {
        await panel("code", "source-list");
        assert(
          code().state.doc.toString().includes(replacement),
          "source missing during editor session",
        );
        await openPickup();
        assert(
          tileImage() === editedTile,
          "atlas changed during editor session",
        );
        await panel("audio", "bpm");
        assert(
          $("step-note").value === "71",
          "note changed during editor session",
        );
        await window.pixelroninCommand("save");
        editorChecks++;
        if (editorChecks % 2 === 0) {
          finishedFrames += value.frame;
          finishedBuffers += value.buffers;
          await window.pixelroninCommand("reload");
          await window.pixelroninCommand("play");
          await until(
            () => $("cartridge-info").textContent.includes("Playing"),
            "rebuilding from disk",
          );
          await send("playGesture");
          sessions++;
        }
        await panel("game");
        last = await sample();
      }
    }
    // Migrate the edited tracker only after all classic-score and endurance assertions.
    await window.pixelroninCommand("reload");
    await panel("audio", "sound-play");
    $("sound-duplicate").click();
    await until(() => $("sound-name"), "song naming dialog");
    $("sound-name").value = "Native reprise";
    document.querySelector(".sound-dialog button[type=submit]").click();
    await until(
      () => document.querySelector("[data-sound-item=native_reprise]"),
      "duplicating a song",
    );
    change("song-bpm", 151);
    await window.pixelroninCommand("save");
    await window.pixelroninCommand("reload");
    await panel("audio", "sound-play");
    document.querySelector("[data-sound-item=native_reprise]").click();
    assert(
      $("song-bpm").value === "151",
      "native song tempo changed on reopen",
    );
    $("sound-tab-effects").click();
    $("effect-music").value = "native_reprise";
    $("effect-music").dispatchEvent(new Event("change", { bubbles: true }));
    $("sound-in-game").click();
    await until(
      () =>
        $("workbench").dataset.view === "game" &&
        $("cartridge-info").textContent.includes("Playing"),
      "native in-game audio mix",
    );
    await send("playGesture");
    const mixed = await until(async () => {
      const value = await sample();
      return value.peak > 0 && value.frame > 24 && value;
    }, "compiled YM2610 audio in the Mac window");
    assert(!failures.length, failures.join("\n"));
    send("pass", {
      project: initialTitle,
      composer_song_reopened: true,
      composer_mix_peak: mixed.peak,
      code_reopened: true,
      atlas_reopened: true,
      score_reopened: true,
      focused_audio_field_saved: true,
      native_dirty_indicator_checked: Boolean(window.probeMacWindow),
      native_hidden_window_restores: nativeRestores,
      title_animation: titleAnimation,
      manual_passage: true,
      graphic_manual_passage: graphicFunction,
      restored_window: windowRestored,
      peak: first.peak,
      first,
      last,
      total_frames: finishedFrames + last.frame,
      total_buffers: finishedBuffers + last.buffers,
      player_sessions: sessions,
      periodic_editor_checks: editorChecks,
      endurance_minutes: window.probeMinutes,
      samples,
      errors: failures,
    });
  }
  addEventListener(
    "DOMContentLoaded",
    () =>
      run().catch((e) => {
        send("log", { message: [String(e), e.stack].filter(Boolean).join("\n") });
        send("snapshot", { name: "error" });
        send("fail", { error: String(e), errors: failures });
      }),
    { once: true },
  );
})();
