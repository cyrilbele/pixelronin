import assert from "node:assert/strict";
import {
  panelHost,
  mount,
  click,
  change,
  editModel,
  confirmName,
  drag,
  json,
  data,
} from "./unit-harness.mjs";
const file = "assets/audio-library.json";
const scoreFile = "assets/audio.json";
const modules = ["sound-view", "sound-music", "sound-effects", "composer"];

export async function audioClock(p) {
  await p.evaluate(() => {
    window.clock = 0;
    window.tones = [];
    window.buffers = [];
    class Audio {
      state = "suspended";
      destination = {};
      get currentTime() {
        return window.clock;
      }
      resume() {
        this.state = "running";
      }
      suspend() {
        this.state = "suspended";
      }
      createOscillator() {
        return {
          frequency: {},
          connect() {},
          disconnect() {},
          start(at) {
            tones.push([at, this.frequency.value]);
          },
          stop() {},
        };
      }
      createGain() {
        return {
          gain: { setValueAtTime() {}, linearRampToValueAtTime() {} },
          connect() {},
          disconnect() {},
        };
      }
      createBuffer(ch, len, rate) {
        const channels = Array.from(
          { length: ch },
          () => new Float32Array(len),
        );
        return { duration: len / rate, getChannelData: (i) => channels[i] };
      }
      createBufferSource() {
        return {
          connect() {},
          disconnect() {},
          stop() {},
          start(at) {
            buffers.push({
              at,
              left: this.buffer.getChannelData(0)[0],
              right: this.buffer.getChannelData(1)[0],
            });
          },
        };
      }
    }
    window.AudioContext = Audio;
  });
}
async function composition(p) {
  const library = await json("sdk/audio/studio-library.json"),
    presets = await json("sdk/audio/presets.json");
  const sample = (await data("sdk/audio/studio-drum.wav")).toString("base64");
  await panelHost(p, {
    files: { [file]: Buffer.from(JSON.stringify(library)).toString("base64") },
    response: {
      audioLibrary: {
        library,
        presets,
        assets: { "assets/samples/studio_drum.wav": sample },
      },
      midiInfo: {
        bpm: 110,
        beats: 4,
        channels: [{ channel: 1, program: 1, polyphony: 2 }],
      },
      midiSong: {
        ...library.songs[0],
        id: "mapped",
        name: "Mapped",
        command: 80,
      },
    },
  });
  await p.evaluate(() => {
    Studio.panels.audio = {
      show() {},
      leave() {},
      reset() {},
      pendingNumber() {
        return false;
      },
    };
    window.SoundEngine = {
      stop() {},
      reset() {},
      pause() {},
      resume() {},
      async play(r) {
        window.lastMix = r;
        r.onTime(0.25);
      },
    };
  });
}
export async function tests(t) {
  await t.test(
    "Tracker edits, rests and SSG audition follow the edited score",
    ["audio"],
    async (p) => {
      const score = await json("sdk/audio/starting-score.json");
      await panelHost(p, {
        files: {
          [scoreFile]: Buffer.from(JSON.stringify(score)).toString("base64"),
        },
        response: { scoreDefaults: score },
      });
      await audioClock(p);
      await p.evaluate(() => (Studio.$("classic-audio").hidden = false));
    },
    async (p) => {
      await mount(p, "audio");
      await change(p, "bpm", 150);
      await change(p, "steps", 4);
      await change(p, "volume-0", 12);
      await change(p, "octave", 4);
      await click(p, "step-1-1");
      await p.locator("#step-1-1").press("ArrowRight");
      await p.keyboard.press("Delete");
      let score = await editModel(p, scoreFile);
      assert.deepEqual(
        score.voices.map((v) => v.steps.length),
        [4, 4],
      );
      assert.equal(score.voices[1].steps[2], null);
      await change(p, "step-note", 69);
      await click(p, "audio-undo");
      await click(p, "audio-redo");
      await click(p, "loop-song");
      await p.locator(".piano button").first().click();
      await click(p, "audition");
      await p.waitForFunction(() => tones.length >= 2);
      await p.evaluate(() => (window.clock = 0.08));
      await p.waitForFunction(() => !!document.querySelector(".sounding"));
      await p.evaluate(() => (window.clock = 4));
      await p.waitForFunction(
        () => Studio.$("audition").getAttribute("aria-pressed") === "false",
      );
      await click(p, "audio-effects");
      await change(p, "effect", 2);
      await change(p, "fx-volume", 9);
      await change(p, "fx-note", 72);
      await change(p, "fx-duration", 144);
      await click(p, "audition");
      await p.waitForFunction(() => tones.at(-1)[1] > 500);
      await click(p, "audition");
      score = await editModel(p, scoreFile);
      assert.deepEqual(score.effects[2], {
        note: 72,
        volume: 9,
        duration_ms: 144,
      });
      await p.evaluate(async () => {
        Studio.edit("assets/audio.json", btoa("{}"));
        await Studio.panels.audio.show();
      });
      assert(await p.locator("#audition").isDisabled());
      assert.match(await p.locator("#audio-body").innerText(), /correction/);
      await p.evaluate(() => Studio.panels.audio.reset());
    },
  );
  await t.test(
    "Arrangement edits reusable blocks and maps MIDI voices without altering the original song",
    modules,
    composition,
    async (p) => {
      await mount(p, "audio");
      assert.equal(await p.locator("[data-sound-item]").count(), 2);
      await click(p, "sound-play");
      await p.waitForFunction(() => window.lastMix);
      assert.deepEqual(await p.evaluate(() => lastMix.commands), [
        { at: 0, value: 64 },
      ]);
      await click(p, "sound-play");
      assert.equal(await p.locator("#sound-play").textContent(), "Resume");
      await click(p, "sound-play");
      await click(p, "sound-stop");
      await p.locator(".mix-button").first().click();
      assert.equal(
        await p.locator(".mix-button").first().getAttribute("aria-pressed"),
        "true",
      );
      await click(p, "sound-duplicate");
      await confirmName(p, "Bridge");
      await change(p, "song-bpm", 135);
      await click(p, "sound-rename");
      await confirmName(p, "Bridge Reprise");
      await p.locator("#sound-block-menu").selectOption("new");
      await p.locator("dialog[open] input[aria-label=Measures]").fill("8");
      await confirmName(p, "Ending");
      await p.locator("#sound-block-menu").selectOption("use:ending");
      await p.locator("#sound-grid-page").selectOption("1");
      await drag(p, "#sound-note-grid", [0.35, 0.47], [0.42, 0.47]);
      const lib = await editModel(p, file);
      const song = lib.songs.find((s) => s.name === "Bridge Reprise");
      const ending = song.patterns.find((x) => x.id === "ending");
      assert.equal(song.bpm, 135);
      assert.equal(lib.songs.find((s) => s.id === "caravan_road").bpm, 112);
      assert.equal(song.order.filter((s) => s === "ending").length, 2);
      assert(ending.notes[0].step >= 64);
      await drag(p, "canvas.velocity-lane", [0.36, 0.5]);
      await click(p, "sound-delete-note");
      await click(p, "sound-undo");
      await click(p, "sound-redo");
      await p.locator(".arr-clip[data-track='7'][data-block='0']").click();
      await drag(p, "#sound-note-grid", [0.65, 0.5]);
      await p.locator(".arr-clip[data-track='4'][data-block='0']").click();
      await p.locator(".arr-clip[data-track='0'][data-block='0']").click();
      await p.locator("#sound-preset").selectOption("Glass bell");
      await click(p, "sound-reserve");
      const checks = p.locator("dialog[open] input[type=checkbox]");
      assert.equal(await checks.count(), 14);
      assert(await checks.nth(0).isDisabled());
      await checks.nth(5).check();
      await p.locator("dialog[open] button[type=submit]").click();
      await p.locator("#sound-midi").setInputFiles({
        name: "chords.mid",
        mimeType: "audio/midi",
        buffer: Buffer.from([1, 2]),
      });
      await confirmName(p, "Mapped");
      await p.locator("[data-sound-item=mapped]").waitFor();
      const req = await p.evaluate(() =>
        calls.find((c) => c.method === "midiSong"),
      );
      assert.deepEqual(req.mapping["1"], [0, 1]);
      assert.equal(req.name, "Mapped");
      await click(p, "sound-new");
      await confirmName(p, "Victory");
      assert(
        (await editModel(p, file)).songs.some((s) => s.name === "Victory"),
      );
    },
  );
  await t.test(
    "Effect editor stores sample cuts, layered envelopes, reservations and mixed audition",
    modules,
    composition,
    async (p) => {
      await mount(p, "audio");
      await click(p, "sound-tab-effects");
      await p.locator("#cut-start_ms").waitFor();
      await change(p, "layer-offset", 35);
      await change(p, "cut-start_ms", 12);
      await change(p, "cut-end_ms", 145);
      await change(p, "cut-fade_out_ms", 24);
      await click(p, "sample-normalize");
      await change(p, "effect-priority", 2);
      let effect = (await editModel(p, file)).effects.find(
        (e) => e.id === "hit",
      );
      assert.equal(effect.layers[0].offset_ms, 35);
      assert.equal(effect.layers[0].cut.normalize, true);
      assert.equal(effect.layers[0].cut.end_ms, 145);
      await click(p, "effect-with-music");
      await p.waitForFunction(() => window.lastMix);
      assert.deepEqual(
        await p.evaluate(() => lastMix.commands.map((c) => c.value)),
        [64, effect.command],
      );
      await click(p, "sound-stop");
      await click(p, "sound-in-game");
      assert.deepEqual(await p.evaluate(() => calls.at(-1).cmd), [
        64,
        effect.command,
      ]);
      await click(p, "effect-add-layer");
      await confirmName(p, "Synth tail");
      await p.getByLabel("Envelope curve").selectOption("pitch");
      await drag(p, "#effect-envelope", [0.48, 0.32]);
      effect = (await editModel(p, file)).effects.find((e) => e.id === "hit");
      assert.equal(effect.layers.at(-1).envelope.length, 3);
      const wave = await data("sdk/audio/studio-drum.wav");
      await p.locator("#sound-wav").setInputFiles({
        name: "Field drum.wav",
        mimeType: "audio/wav",
        buffer: wave,
      });
      await confirmName(p, "Field drum");
      await p.locator("[data-sound-item=field_drum]").waitFor();
      const lib = await editModel(p, file);
      assert(lib.samples.some((s) => s.id === "field_drum"));
      assert(lib.effects.some((e) => e.id === "field_drum"));
      await click(p, "sound-duplicate");
      await confirmName(p, "Field echo");
      assert(
        (await editModel(p, file)).effects.some((e) => e.name === "Field echo"),
      );
      await p.evaluate(() => {
        Studio.panels.audio.leave();
        Studio.panels.audio.reset();
      });
    },
  );
  await t.test(
    "Audio transport schedules signed stereo PCM and caches only the same draft",
    ["sound-engine"],
    async (p) => {
      const kernel = (await data("tests/unit/fixtures/machine.wasm")).toString(
        "base64",
      );
      await panelHost(p, {
        response: { audioPreview: { rom: "AQ==", kernel } },
      });
      await audioClock(p);
    },
    async (p) => {
      await p.evaluate(async () => {
        window.times = [];
        window.ended = 0;
        window.playDraft = (changes) =>
          SoundEngine.play({
            changes,
            commands: [{ at: 0, value: 64 }],
            seconds: 0.001,
            onTime: (t) => times.push(t),
            onEnd: () => ended++,
          });
        await playDraft({});
      });
      const first = await p.evaluate(() => buffers[0]);
      assert.equal(first.left, -1234 / 32768);
      assert.equal(first.right, 4321 / 32768);
      await p.evaluate(async () => {
        await SoundEngine.pause();
        await SoundEngine.resume();
        window.clock = 1;
      });
      await p.waitForFunction(() => window.ended === 1);
      await p.evaluate(async () => {
        await playDraft({});
        SoundEngine.stop();
        await playDraft({ a: "x" });
        SoundEngine.reset();
      });
      assert.deepEqual(await p.evaluate(() => calls.map((x) => x.kernel)), [
        true,
        false,
      ]);
    },
  );
}
