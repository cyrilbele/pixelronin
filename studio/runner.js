"use strict";
(() => {
  const $ = (id) => document.getElementById(id);
  const view = $("canvas").getContext("2d", { alpha: false });
  const decoder = new TextDecoder();
  const unpack64 = (id) =>
    Uint8Array.from(atob($(id).textContent.trim()), (c) => c.charCodeAt(0));
  const period = (1000 * 405504) / 24000000;
  const keymap = {
    ArrowUp: 1,
    ArrowDown: 2,
    ArrowLeft: 4,
    ArrowRight: 8,
    KeyZ: 16,
    Space: 16,
    KeyX: 32,
    KeyC: 64,
    KeyV: 128,
    Enter: 256,
  };
  const held = new Set(),
    fingers = new Map(),
    voices = new Set();
  let core,
    rom,
    machine,
    modulePromise,
    generation = 0,
    playing = false,
    muted = false;
  let soundQueue = [];
  let pendingPress = 0,
    studioController = 0;
  if (document.body.dataset.studio)
    window.addEventListener("message", (event) => {
      if (
        event.source === parent &&
        event.data?.pixelronin === "audition" &&
        core &&
        Array.isArray(event.data.commands) &&
        event.data.commands.length <= 4
      ) {
        const first = Math.max(12, core.pr_stat(0) + 1);
        soundQueue = event.data.commands
          .filter((n) => Number.isInteger(n) && n >= 32 && n <= 223)
          .map((value, i) => ({ frame: first + i * 4, value }));
      }
      if (
        event.source === parent &&
        event.data?.pixelronin === "controller" &&
        Number.isInteger(event.data.buttons)
      )
        studioController = event.data.buttons & 511;
    });
  let audio,
    cursor = 0,
    last = 0,
    debt = 0,
    replay = null,
    replayPosition = 0,
    replayMask = 0;
  function error(message) {
    $("error").textContent = message;
    $("error").hidden = !message;
  }
  function text(e, name) {
    return decoder.decode(
      new Uint8Array(
        e.memory.buffer,
        e[`pr_${name}_ptr`](),
        e[`pr_${name}_len`](),
      ),
    );
  }
  function draw() {
    const bytes = new Uint8ClampedArray(
      core.memory.buffer,
      core.pr_pixels(),
      320 * 224 * 4,
    );
    view.putImageData(new ImageData(bytes, 320, 224), 0, 0);
  }
  function hush() {
    for (const s of voices) {
      try {
        s.stop();
      } catch {}
    }
    voices.clear();
    cursor = 0;
  }
  function transport(on) {
    playing = on;
    last = 0;
    debt = 0;
    document.body.classList.toggle("playing", on);
    $("play").innerHTML = on
      ? '<span aria-hidden="true">Ⅱ</span> Pause'
      : '<span aria-hidden="true">▶</span> Play';
    $("status").textContent = on
      ? replay
        ? "Playing replay"
        : "Playing"
      : "Paused";
    if (!on) {
      pendingPress = 0;
      held.clear();
      fingers.clear();
      hush();
    }
  }
  async function unlockAudio() {
    if (muted) return;
    try {
      const Audio = window.AudioContext || window.webkitAudioContext;
      if (!audio && Audio) audio = new Audio();
      if (audio?.state === "suspended") await audio.resume();
    } catch {
      muted = true;
      $("mute").textContent = "Sound off";
      $("mute").setAttribute("aria-pressed", "true");
    }
  }
  function emitAudio() {
    if (muted || audio?.state !== "running") return;
    const n = core.pr_stat(1);
    if (!n || n > 1024) return;
    const src = new Int16Array(core.memory.buffer, core.pr_audio(), n * 2);
    const buffer = audio.createBuffer(2, n, 55556);
    for (let channel = 0; channel < 2; channel++) {
      const part = buffer.getChannelData(channel);
      for (let i = 0; i < n; i++) part[i] = src[2 * i + channel] / 32768;
    }
    const now = audio.currentTime;
    if (cursor < now || cursor > now + 0.16) {
      hush();
      cursor = now + 0.022;
    }
    const node = audio.createBufferSource();
    node.buffer = buffer;
    node.connect(audio.destination);
    voices.add(node);
    node.onended = () => {
      voices.delete(node);
      node.disconnect();
    };
    node.start(cursor);
    cursor += buffer.duration;
  }
  function pad() {
    if (replay) {
      const frame = core.pr_stat(0) + 1;
      while (
        replayPosition < replay.events.length &&
        replay.events[replayPosition].frame <= frame
      )
        replayMask = replay.events[replayPosition++].buttons;
      return replayMask;
    }
    let mask = pendingPress;
    pendingPress = 0;
    for (const key of held) mask |= keymap[key];
    for (const value of fingers.values()) mask |= value;
    mask |= document.body.dataset.studio
      ? studioController
      : pixelroninGamepadMask();
    return mask;
  }
  function tick(now) {
    if (playing && core) {
      debt += last ? Math.min(now - last, 5 * period) : period;
      last = now;
      let advanced = false;
      try {
        while (debt >= period) {
          if (soundQueue.length && core.pr_stat(0) >= soundQueue[0].frame)
            core.pr_sound_command(soundQueue.shift().value);
          if (core.pr_step(pad())) throw Error("Cartridge stopped");
          emitAudio();
          debt -= period;
          advanced = true;
        }
        if (advanced) draw();
      } catch (e) {
        transport(false);
        error(e.message);
      }
    }
    requestAnimationFrame(tick);
  }
  async function load(
    data,
    { preview = true, run = false, recording = null } = {},
  ) {
    const serial = ++generation;
    if (!data.length || data.length > 4 * 1024 * 1024)
      throw Error("The cartridge ZIP must be 4 MiB or smaller.");
    const candidate = await WebAssembly.instantiate(await modulePromise, {});
    const e = candidate.exports;
    if (e.pr_abi() !== 1) throw Error("Unsupported player version.");
    const addr = e.pr_reserve(data.length);
    if (!addr) throw Error("Cartridge is too large.");
    new Uint8Array(e.memory.buffer).set(data, addr);
    if (e.pr_load() !== 0) throw Error(text(e, "error"));
    if (preview) for (let i = 0; i < 8; i++) e.pr_step(0);
    if (serial !== generation) return;
    transport(false);
    machine = candidate;
    core = machine.exports;
    soundQueue = [];
    rom = data;
    replay = recording;
    replayPosition = 0;
    replayMask = 0;
    $("title").textContent = text(e, "title");
    document.title = `${text(e, "title")} · PixelRonin`;
    for (const id of ["play", "reset", "export"]) $(id).disabled = false;
    draw();
    error("");
    transport(run);
    if (!run) $("status").textContent = "Ready to play";
    window.dispatchEvent(new Event("pixelronin-loaded"));
  }
  function attempt(action) {
    Promise.resolve()
      .then(action)
      .catch((e) => error(e.message || String(e)));
  }
  function start() {
    if (!core) return;
    if (!muted && audio?.state !== "running") unlockAudio();
    if (!playing) transport(true);
  }
  $("play").onclick = () => {
    if (playing) transport(false);
    else start();
    $("canvas").focus({ preventScroll: true });
  };
  $("reset").onclick = () =>
    attempt(() =>
      load(rom, { run: playing, preview: !replay, recording: replay }),
    );
  $("mute").onclick = () => {
    muted = !muted;
    $("mute").textContent = muted ? "Sound off" : "Sound on";
    $("mute").setAttribute("aria-pressed", String(muted));
    if (muted) hush();
    else unlockAudio();
  };
  if (!$("screen").requestFullscreen) $("full").hidden = true;
  $("full").onclick = () =>
    attempt(() =>
      document.fullscreenElement
        ? document.exitFullscreen()
        : $("screen").requestFullscreen(),
    );
  $("canvas").onclick = start;
  $("import").onchange = (event) =>
    attempt(async () => {
      const file = event.target.files[0];
      event.target.value = "";
      if (!file) return;
      if (file.size > 4194304) throw Error("The ZIP size limit is 4 MiB.");
      await load(new Uint8Array(await file.arrayBuffer()));
    });
  $("export").onclick = () => {
    const url = URL.createObjectURL(
      new Blob([rom], { type: "application/zip" }),
    );
    const a = document.createElement("a");
    a.href = url;
    a.download = `${text(core, "id")}.zip`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 2000);
  };
  $("replay").onchange = (event) =>
    attempt(async () => {
      const f = event.target.files[0];
      event.target.value = "";
      if (!f) return;
      if (!core) throw Error("Load a cartridge first.");
      if (f.size > 1024 * 1024) throw Error("The replay size limit is 1 MiB.");
      const current = rom;
      const r = JSON.parse(await f.text());
      if (r.schema !== 1 || !Array.isArray(r.events))
        throw Error("Unknown replay format.");
      let previous = 0;
      for (const e of r.events) {
        if (
          !Number.isSafeInteger(e.frame) ||
          e.frame <= previous ||
          e.frame > 4294967295 ||
          !Number.isInteger(e.buttons) ||
          e.buttons < 0 ||
          e.buttons > 511
        )
          throw Error("Invalid replay event.");
        previous = e.frame;
      }
      if (r.cartridge_sha256 != null) {
        const bytes = new Uint8Array(
          await crypto.subtle.digest("SHA-256", current),
        );
        if (
          Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("") !==
          r.cartridge_sha256
        )
          throw Error("This replay belongs to a different cartridge.");
      }
      if (current !== rom) return;
      unlockAudio();
      await load(current, { preview: false, run: true, recording: r });
    });
  window.addEventListener("keydown", (e) => {
    if (
      e.ctrlKey ||
      e.metaKey ||
      e.altKey ||
      e.target.closest("button,label,summary,input")
    )
      return;
    if (e.code === "KeyP" && !e.repeat) {
      e.preventDefault();
      if (playing) transport(false);
      else start();
      return;
    }
    if (e.code === "KeyR" && !e.repeat && core) {
      e.preventDefault();
      $("reset").click();
      return;
    }
    if (e.code in keymap) {
      e.preventDefault();
      start();
      if (!held.has(e.code)) pendingPress |= keymap[e.code];
      held.add(e.code);
    }
  });
  window.addEventListener("keyup", (e) => held.delete(e.code));
  for (const b of document.querySelectorAll("[data-pad]")) {
    b.onpointerdown = (e) => {
      e.preventDefault();
      b.setPointerCapture(e.pointerId);
      start();
      const bit = Number(b.dataset.pad);
      pendingPress |= bit;
      fingers.set(e.pointerId, bit);
    };
    b.onlostpointercapture =
      b.onpointercancel =
      b.onpointerup =
        (e) => fingers.delete(e.pointerId);
  }
  window.addEventListener("blur", () => {
    pendingPress = 0;
    held.clear();
    fingers.clear();
    // An embedded preview keeps running while the developer edits another pane.
    if (playing && !document.body.dataset.studio) transport(false);
  });
  document.addEventListener("visibilitychange", () => {
    if (document.hidden && playing) transport(false);
  });
  modulePromise = WebAssembly.compile(unpack64("kernel"));
  attempt(() => load(unpack64("cartridge")));
  requestAnimationFrame(tick);
})();
