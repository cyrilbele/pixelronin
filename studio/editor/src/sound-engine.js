"use strict";
// Both the editor transport and Build & Play use the packaged Neo Geo board and its YM2610 PCM.
const SoundEngine = (() => {
  const unpack = (s) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
  let context,
    module,
    token = 0,
    timer,
    animation,
    cached,
    nodes = new Set();
  function stop() {
    ++token;
    clearInterval(timer);
    cancelAnimationFrame(animation);
    for (const node of nodes) {
      try {
        node.stop();
      } catch {}
    }
    nodes.clear();
  }
  async function play({ changes, commands, seconds, onTime, onEnd }) {
    stop();
    const ticket = token;
    context ||= new (window.AudioContext || window.webkitAudioContext)();
    await context.resume();
    if (ticket !== token) return;
    const key = Studio.project.generation + JSON.stringify(changes);
    if (!cached || cached.key !== key) {
      const data = await Studio.call("audioPreview", {
        changes,
        kernel: !module,
      });
      if (ticket !== token) return;
      if (data.kernel) module = await WebAssembly.compile(unpack(data.kernel));
      if (ticket !== token) return;
      cached = { key, rom: unpack(data.rom) };
    }
    const e = (await WebAssembly.instantiate(module, {})).exports;
    if (ticket !== token) return;
    const addr = e.pr_reserve(cached.rom.length);
    if (!addr) throw Error("The audio cartridge exceeded the player capacity.");
    new Uint8Array(e.memory.buffer).set(cached.rom, addr);
    if (e.pr_load()) throw Error("Could not load the audition cartridge.");
    for (let n = 0; n < 12; n++) e.pr_step(0);
    let rendered = 0,
      command = 0;
    const start = context.currentTime + 0.065;
    const fill = () => {
      while (
        rendered / 55556 < seconds &&
        start + rendered / 55556 < context.currentTime + 0.18
      ) {
        while (
          command < commands.length &&
          commands[command].at <= rendered / 55556
        )
          e.pr_sound_command(commands[command++].value);
        if (e.pr_step(0)) throw Error("The audio cartridge stopped.");
        const frames = Math.min(
          e.pr_stat(1),
          Math.ceil(seconds * 55556 - rendered),
        );
        if (frames <= 0) break;
        const data = new Int16Array(e.memory.buffer, e.pr_audio(), frames * 2);
        const buffer = context.createBuffer(2, frames, 55556);
        for (let c = 0; c < 2; c++) {
          const a = buffer.getChannelData(c);
          for (let n = 0; n < frames; n++) a[n] = data[n * 2 + c] / 32768;
        }
        const node = context.createBufferSource();
        node.buffer = buffer;
        node.connect(context.destination);
        nodes.add(node);
        node.onended = () => nodes.delete(node);
        node.start(Math.max(context.currentTime, start + rendered / 55556));
        rendered += frames;
      }
    };
    const sync = () => {
      if (ticket !== token) return;
      const now = Math.max(0, context.currentTime - start);
      if (now >= seconds) {
        stop();
        onEnd();
        return;
      }
      onTime(now);
      animation = requestAnimationFrame(sync);
    };
    fill();
    timer = setInterval(() => {
      try {
        fill();
      } catch (e) {
        stop();
        onEnd();
        Studio.showError(e);
      }
    }, 30);
    sync();
  }
  return {
    play,
    stop,
    pause: () => context?.suspend(),
    resume: () => context?.resume(),
    reset() {
      stop();
      cached = null;
    },
  };
})();
