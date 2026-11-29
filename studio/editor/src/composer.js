"use strict";
(() => {
  const {
    project,
    panels,
    call,
    file,
    edit,
    encode,
    decode,
    bytes64,
    status,
    $,
    safe,
  } = Studio;
  const {
    el,
    box,
    action,
    field,
    select,
    input,
    check,
    details,
    upload,
    dialog,
    voices,
    colors,
    wav,
  } = SoundView;
  const classic = panels.audio,
    root = $("sound-studio"),
    path = "assets/audio-library.json";
  const ui = {
    mode: "music",
    song: null,
    effect: null,
    block: 0,
    voice: 0,
    layer: 0,
    note: -1,
    grid: 1,
    gridPage: 0,
    tool: "draw",
    octave: 5,
    detail: false,
    query: "",
    playing: false,
    env: "volume",
    wave: false,
  };
  const clone = (o) => JSON.parse(JSON.stringify(o)),
    unpack = (s) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
  const cut = () => ({
    start_ms: 0,
    end_ms: null,
    fade_in_ms: 0,
    fade_out_ms: 0,
    normalize: false,
    repeat: false,
  });
  let presets = {};
  const patch = () => clone(presets["Silk lead"]);
  const slug = (s) =>
    s
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "_")
      .replace(/^_|_$/g, "")
      .replace(/^(?![a-z])/, "item_")
      .slice(0, 48);
  const unique = (name, list) => {
    const base = slug(name);
    let id = base;
    for (let i = 2; list.some((x) => x.id === id); i++) id = base + "_" + i;
    return id;
  };
  let lib = null,
    currentKey,
    baseline = null,
    baseRaw = null,
    isClassic = false,
    serial = 0,
    playSerial = 0,
    assets = new Map(),
    undo = [],
    redo = [],
    waveCache = new Map(),
    mute = new Set(),
    solo = new Set();
  const song = () => lib?.songs.find((x) => x.id === ui.song) || lib?.songs[0],
    effect = () =>
      lib?.effects.find((x) => x.id === ui.effect) || lib?.effects[0];
  const pattern = () =>
    song()?.patterns.find((p) => p.id === song()?.order[ui.block]) ||
    song()?.patterns[0];
  const track = () =>
      song()?.tracks.find((t) => t.voice === ui.voice) || song()?.tracks[0],
    layer = () => effect()?.layers[ui.layer];
  const length = (p) => p.steps ?? p.bars * song().beats * 4;
  const item = () => (ui.mode === "music" ? song() : effect());
  const songSteps = () =>
    song().order.reduce(
      (n, id) => n + length(song().patterns.find((p) => p.id === id)),
      0,
    );
  const effectMs = () =>
    Math.max(
      1,
      ...(effect()?.layers || []).map((l) => l.offset_ms + l.duration_ms),
    );
  function normalizeSelection() {
    if (!lib) return;
    ui.song = song()?.id;
    ui.effect = effect()?.id;
    ui.block = Math.max(0, Math.min(ui.block, (song()?.order.length || 1) - 1));
    ui.voice = track()?.voice ?? 0;
    ui.layer = Math.max(
      0,
      Math.min(ui.layer, (effect()?.layers.length || 1) - 1),
    );
  }
  function updateFiles() {
    const raw = JSON.stringify(lib);
    const data =
      raw === baseline ? baseRaw : encode(JSON.stringify(lib, null, 2) + "\n");
    edit(path, data);
    for (const [p, b64] of assets) {
      const referenced = lib.samples.some((s) => s.path === p);
      edit(p, referenced && data !== null ? b64 : null);
    }
    currentKey = data;
  }
  function persisted() {
    if ((project.edits.get(path) ?? project.originals.get(path)) != null)
      return;
    const raw = encode(JSON.stringify(lib, null, 2) + "\n");
    edit(path, raw);
    currentKey = raw;
    for (const [p, b] of assets)
      if (lib.samples.some((s) => s.path === p)) edit(p, b);
  }
  function stop(redraw = false) {
    ++playSerial;
    SoundEngine.stop();
    ui.playing = false;
    ui.paused = false;
    ui.elapsed = 0;
    if (redraw && lib && !isClassic) render();
  }
  function mutate(fn, refresh = true) {
    const before = JSON.stringify(lib);
    try {
      fn();
    } catch (e) {
      lib = JSON.parse(before);
      throw e;
    }
    if (before !== JSON.stringify(lib)) {
      stop();
      undo.push(before);
      if (undo.length > 60) undo.shift();
      redo = [];
      updateFiles();
    }
    normalizeSelection();
    if (refresh) render();
  }
  function restore(back) {
    if (isClassic) return back ? classic.undo() : classic.redo();
    const from = back ? undo : redo,
      to = back ? redo : undo;
    if (!from.length) return;
    stop();
    to.push(JSON.stringify(lib));
    lib = JSON.parse(from.pop());
    updateFiles();
    normalizeSelection();
    render();
  }
  function viewClassic(on) {
    stop();
    isClassic = on;
    root.hidden = on;
    $("classic-audio").hidden = !on;
    return on ? classic.show() : load();
  }
  async function load() {
    const ticket = ++serial;
    if (isClassic) return classic.show();
    const raw = await file(path),
      old = raw === null ? await file("assets/audio.json") : null;
    if (ticket !== serial || project.panel !== "audio") return;
    if (!lib || currentKey !== raw || (raw === null && ui.old !== old)) {
      try {
        const reply = await call("audioLibrary", {
          changes: Object.fromEntries(project.edits),
        });
        if (ticket !== serial || project.panel !== "audio") return;
        lib = reply.library;
        presets = reply.presets;
        assets = new Map(Object.entries(reply.assets));
        baseline = JSON.stringify(lib);
        baseRaw = raw;
        currentKey = raw;
        ui.old = old;
        undo = [];
        redo = [];
        waveCache.clear();
        if (!ui.effect)
          ui.effect = lib.effects.find((e) => e.layers.length > 1)?.id;
      } catch (e) {
        if (old !== null && raw === null) {
          await viewClassic(true);
          return;
        }
        if (raw !== null) {
          stop();
          lib = null;
          currentKey = undefined;
          root.hidden = false;
          $("classic-audio").hidden = true;
          root.replaceChildren(
            box(
              "sound-recovery",
              el("h2", "Audio library needs attention"),
              el("p", e.message || String(e)),
              action(
                "Edit " + path,
                async () => {
                  await Studio.showPanel("code");
                  await panels.code.locate(path, 1, 1);
                },
                "edit-library-source",
              ),
            ),
          );
          status("Check the audio library source", "error");
          return;
        }
        throw e;
      }
    }
    normalizeSelection();
    root.hidden = false;
    $("classic-audio").hidden = true;
    render();
  }
  async function waveFor(sample) {
    if (!sample) return null;
    const data = assets.get(sample.path) ?? (await file(sample.path));
    if (!data) return null;
    const cached = waveCache.get(sample.path);
    if (cached?.data === data) return cached.wave;
    const wave = wav(unpack(data));
    waveCache.set(sample.path, { data, wave });
    return wave;
  }
  function newCommand(isSong) {
    const list = isSong ? lib.songs : lib.effects;
    for (let c = isSong ? 64 : 128; c < (isSong ? 128 : 224); c++)
      if (list.every((x) => x.command !== c)) return c;
    throw Error("The cartridge command slots are full.");
  }
  const newTrack = (name, v) => ({
    name,
    voice: v,
    instrument: patch(),
    sample: v >= 7 ? (lib.samples[0]?.id ?? null) : null,
  });
  function newLayer(name, v) {
    return {
      ...newTrack(name, v),
      offset_ms: 0,
      duration_ms: 210,
      pitch: 69,
      cut: cut(),
      envelope: [
        { at: 0, pitch: 0, volume: 100 },
        { at: 100, pitch: 0, volume: 0 },
      ],
    };
  }
  async function askName(title, value = "") {
    return dialog(title, (body) => {
      const n = input("Name", value, () => {}, {
        type: "text",
        id: "sound-name",
      });
      n.required = true;
      n.maxLength = 64;
      body.append(field("Name", n));
      return () => {
        if (
          !n.value.trim() ||
          new TextEncoder().encode(n.value.trim()).length > 64
        )
          throw Error("Choose a name up to 64 UTF-8 bytes.");
        return n.value.trim();
      };
    });
  }
  async function libraryAction(which) {
    const music = ui.mode === "music";
    const list = music ? lib.songs : lib.effects,
      selected = item(),
      kind = music ? "song" : "effect";
    const name = await askName(
      { new: "New ", rename: "Rename ", duplicate: "Duplicate " }[which] + kind,
      which === "rename"
        ? selected.name
        : which === "duplicate"
          ? selected.name + " copy"
          : "",
    );
    if (!name) return;
    mutate(() => {
      if (which === "rename") {
        selected.name = name;
        return;
      }
      const id = unique(name, list),
        command = newCommand(music);
      let data;
      if (which === "duplicate") {
        data = { ...clone(selected), id, name, command };
      } else if (music) {
        const v = voices.findIndex(
          (_, v) => v < 7 && !lib.reserved.includes(v),
        );
        data = {
          id,
          name,
          command,
          bpm: 112,
          beats: 4,
          looped: true,
          tracks: v >= 0 ? [newTrack("Lead", v)] : [],
          patterns: [
            { id: "theme", name: "Theme", bars: 1, steps: null, notes: [] },
          ],
          order: ["theme"],
        };
      } else {
        const v = lib.reserved.find((v) => v < 7 || lib.samples.length);
        data = {
          id,
          name,
          command,
          priority: 1,
          instances: 1,
          layers: v === undefined ? [] : [newLayer("Layer 1", v)],
        };
      }
      list.push(data);
      selectItem(data, false);
    });
  }
  function selectItem(data, refresh = true) {
    stop();
    if (ui.mode === "music") {
      ui.song = data.id;
      ui.block = 0;
      ui.gridPage = 0;
      ui.voice = data.tracks[0]?.voice ?? 0;
      ui.note = -1;
      ui.wave = false;
    } else {
      ui.effect = data.id;
      ui.layer = 0;
    }
    if (refresh) render();
  }
  async function importWav(f, target = null) {
    const generation = project.generation;
    const data = new Uint8Array(await f.arrayBuffer()),
      wave = wav(data),
      b64 = bytes64(data);
    const name = await askName(
      "Import WAV sample",
      f.name.replace(/\.wav$/i, ""),
    );
    if (!name || generation !== project.generation) return;
    const id = unique(name, lib.samples),
      p = "assets/samples/" + id + ".wav";
    if (Studio.paths().includes(p))
      throw Error("That sample path already exists.");
    const isFx = ui.mode === "effects";
    const v = isFx
      ? lib.reserved.find((v) => v >= 7)
      : voices.findIndex(
          (_, i) =>
            i >= 7 &&
            !lib.reserved.includes(i) &&
            !song()?.tracks.some((t) => t.voice === i),
        );
    mutate(() => {
      lib.samples.push({ id, name, path: p, root: 60, edit: cut() });
      assets.set(p, b64);
      waveCache.set(p, { data: b64, wave });
      if (target) {
        target.sample = id;
        if (target.cut) target.cut = cut();
      } else if (isFx && v !== undefined) {
        const l = newLayer(name, v);
        l.sample = id;
        l.duration_ms = Math.min(30000, wave.ms);
        const e = {
          name,
          id: unique(name, lib.effects),
          command: newCommand(false),
          priority: 1,
          instances: 1,
          layers: [l],
        };
        lib.effects.push(e);
        selectItem(e, false);
      } else if (!isFx && song() && ((track()?.voice ?? 0) >= 7 || v >= 0)) {
        const t = track()?.voice >= 7 ? track() : newTrack(name, v);
        if (!song().tracks.includes(t)) song().tracks.push(t);
        t.sample = id;
        ui.voice = t.voice;
        ui.wave = true;
      }
    });
    status("Imported " + name + " · " + wave.ms + " ms");
  }
  async function importMidi(f) {
    const data = bytes64(new Uint8Array(await f.arrayBuffer())),
      info = await call("midiInfo", { data });
    const result = await dialog(
      "Map MIDI channels",
      (body) => {
        const name = input(
          "Song name",
          f.name.replace(/\.midi?$/i, ""),
          () => {},
          { type: "text" },
        );
        name.required = true;
        body.append(
          field("Song name", name),
          el(
            "p",
            info.bpm +
              " BPM · " +
              info.beats +
              "/4 · sixteenth-note quantization",
            "sound-meta",
          ),
        );
        const used = new Set(),
          maps = [];
        for (const c of info.channels) {
          const available = voices
            .map((_, i) => i)
            .filter(
              (i) => !lib.reserved.includes(i) && (i < 7 || lib.samples.length),
            );
          const preferred = available
            .filter((v) => !used.has(v) && (c.channel === 10 ? v >= 7 : v < 7))
            .slice(0, c.polyphony);
          preferred.forEach((v) => used.add(v));
          const row = box("mapping-voices");
          const checks = [];
          for (const v of available) {
            const q = check(voices[v], preferred.includes(v), () => {});
            checks.push([v, q.querySelector("input")]);
            row.append(q);
          }
          const preset = select(
            "Channel " + c.channel + " FM preset",
            Object.keys(presets),
            "Silk lead",
            () => {},
          );
          const sample = select(
            "Channel " + c.channel + " sample",
            lib.samples.map((s) => [s.id, s.name]),
            lib.samples[0]?.id,
            () => {},
          );
          body.append(
            el(
              "h3",
              "Channel " +
                c.channel +
                " · program " +
                (c.program + 1) +
                " · " +
                c.polyphony +
                " simultaneous",
            ),
            row,
            box(
              "sound-pair",
              field("FM preset", preset),
              lib.samples.length ? field("ADPCM sample", sample) : null,
            ),
          );
          maps.push([c.channel, checks, preset, sample]);
        }
        return async () => {
          const mapping = Object.fromEntries(
            maps.map(([k, items]) => [
              k,
              items.filter(([, n]) => n.checked).map(([v]) => v),
            ]),
          );
          const instruments = Object.fromEntries(
            maps.map(([k, , preset, sample]) => [
              k,
              { preset: preset.value, sample: sample.value || null },
            ]),
          );
          return call("midiSong", {
            data,
            name: name.value.trim(),
            mapping,
            instruments,
            sample: null,
            changes: draft(),
          });
        };
      },
      "Import song",
    );
    if (result)
      mutate(() => {
        lib.songs.push(result);
        selectItem(result, false);
      });
  }
  function draft(library = lib) {
    const d = Object.fromEntries(project.edits);
    d[path] = encode(JSON.stringify(library));
    for (const [p, b] of assets)
      if (library.samples.some((s) => s.path === p)) d[p] = b;
    return d;
  }
  function active(cmd, v) {
    const prefix = cmd + ":";
    const any = [...solo].some((k) => k.startsWith(prefix));
    return !mute.has(prefix + v) && (!any || solo.has(prefix + v));
  }
  function mixButton(kind, cmd, v) {
    const set = kind === "M" ? mute : solo,
      key = cmd + ":" + v;
    const b = action(kind, () => {
      stop();
      if (set.has(key)) set.delete(key);
      else set.add(key);
      render();
    });
    b.className = "mix-button";
    b.setAttribute(
      "aria-label",
      (kind === "M" ? "Mute " : "Solo ") + voices[v],
    );
    b.setAttribute("aria-pressed", set.has(key));
    return b;
  }
  function auditionLib() {
    const copy = clone(lib);
    for (const s of copy.songs) {
      s.tracks = s.tracks.filter((t) => active(s.command, t.voice));
      for (const p of s.patterns)
        p.notes = p.notes.filter((n) => active(s.command, n.voice));
    }
    for (const e of copy.effects)
      e.layers = e.layers.filter((l) => active(e.command, l.voice));
    return copy;
  }
  async function play(withMusic = false) {
    if (ui.playing && ui.mix === withMusic) {
      ui.paused = !ui.paused;
      render();
      status(ui.paused ? "Audition paused" : "Playing on the YM2610");
      if (ui.paused) await SoundEngine.pause();
      else await SoundEngine.resume();
      return;
    }
    const music = ui.mode === "music",
      s = song(),
      e = effect();
    if ((music && !s) || (!music && !e)) return;
    stop();
    const ticket = playSerial;
    ui.playing = true;
    ui.mix = withMusic;
    ui.elapsed = 0;
    render();
    status("Preparing YM2610 audition…");
    const both = !music && withMusic && s,
      seconds = music
        ? s.looped
          ? Infinity
          : (songSteps() * 15) / s.bpm
        : effectMs() / 1000 + (both ? 0.4 : 0.06);
    const commands = music
      ? [{ at: 0, value: s.command }]
      : [
          ...(both ? [{ at: 0, value: s.command }] : []),
          { at: both ? 0.15 : 0, value: e.command },
        ];
    try {
      await SoundEngine.play({
        changes: draft(auditionLib()),
        commands,
        seconds,
        onTime: (time) => {
          ui.elapsed = time;
          updateCursor(both ? 0.15 : 0);
        },
        onEnd: () => {
          if (ticket === playSerial) {
            stop(true);
            status("Audition finished");
          }
        },
      });
      if (ticket === playSerial && !ui.paused) status("Playing on the YM2610");
    } catch (err) {
      if (ticket === playSerial) {
        stop(true);
        throw err;
      }
    }
  }
  function updateCursor(delay = 0) {
    const s = song(),
      time = ui.elapsed || 0,
      step = s ? ((time * s.bpm) / 15) % songSteps() : 0;
    let block = 0,
      inside = step;
    if (s) {
      for (; block < s.order.length - 1; block++) {
        let len = length(s.patterns.find((p) => p.id === s.order[block]));
        if (inside < len) break;
        inside -= len;
      }
    }
    const sounding = new Set();
    if (ui.playing && ui.mode === "music" && s) {
      const p = s.patterns.find((p) => p.id === s.order[block]);
      for (const n of p.notes)
        if (
          n.step <= inside &&
          inside < n.step + n.length &&
          active(s.command, n.voice)
        )
          sounding.add(n.voice);
    } else if (ui.playing && effect()) {
      const ms = (time - delay) * 1000;
      for (const l of effect().layers)
        if (
          l.offset_ms <= ms &&
          ms < l.offset_ms + l.duration_ms &&
          active(effect().command, l.voice)
        )
          sounding.add(l.voice);
    }
    for (const row of root.querySelectorAll("[data-gate]"))
      row.classList.toggle("sounding", sounding.has(+row.dataset.gate));
    for (const n of root.querySelectorAll("[data-playhead]")) {
      const mode = n.dataset.playhead;
      const value =
        mode === "song"
          ? step / songSteps()
          : mode === "pattern"
            ? block === ui.block
              ? (inside - Number(n.dataset.first)) / Number(n.dataset.count)
              : -1
            : ((time - delay) * 1000) / effectMs();
      n.hidden = !ui.playing || value < 0 || value > 1;
      n.style.left = value * 100 + "%";
    }
    const read = $("sound-clock");
    if (read)
      read.textContent =
        ui.mode === "music" && s
          ? String(Math.floor(step / (s.beats * 4)) + 1).padStart(3, "0") +
            ":" +
            String((Math.floor(step / 4) % s.beats) + 1).padStart(2, "0")
          : time.toFixed(3) + " s";
  }
  function cursor(kind) {
    const n = el("i", undefined, "sound-playhead");
    n.dataset.playhead = kind;
    n.hidden = true;
    return n;
  }
  function switchMode(mode) {
    if (ui.mode !== mode) {
      stop();
      ui.mode = mode;
      ui.query = "";
      ui.detail = false;
      render();
    }
  }
  function sidebar() {
    const music = ui.mode === "music";
    const side = box(
      "sound-library",
      box("sound-title", el("span", "YM2610", "eyebrow"), el("h1", "Audio")),
    );
    const tabs = box("sound-tabs");
    for (const [key, name] of [
      ["music", "Music"],
      ["effects", "Sound effects"],
    ]) {
      const b = action(name, () => switchMode(key), "sound-tab-" + key);
      b.setAttribute("aria-pressed", key === ui.mode);
      tabs.append(b);
    }
    side.append(tabs, el("h2", music ? "Song library" : "Sound library"));
    const imports = details(
      "Import",
      ...(music
        ? [upload("MIDI song…", ".mid,.midi", importMidi, "sound-midi")]
        : []),
      upload(
        music ? "WAV sample…" : "WAV effect…",
        ".wav",
        importWav,
        "sound-wav",
      ),
    );
    imports.className = "sound-import";
    side.append(
      box(
        "library-actions",
        action("+ New", () => libraryAction("new"), "sound-new"),
        imports,
      ),
    );
    const search = el("input");
    search.type = "search";
    search.placeholder = music ? "Search songs…" : "Search sound effects…";
    search.setAttribute("aria-label", search.placeholder);
    search.value = ui.query;
    const list = box("sound-items");
    const fill = () => {
      list.replaceChildren();
      for (const x of (music ? lib.songs : lib.effects).filter((x) =>
        x.name.toLowerCase().includes(ui.query.toLowerCase()),
      )) {
        const b = action("", () => selectItem(x));
        b.dataset.soundItem = x.id;
        b.setAttribute("aria-current", x.id === item()?.id);
        b.append(
          el("span", x.name),
          el(
            "small",
            music
              ? x.bpm + " BPM"
              : x.layers.length +
                  " " +
                  (x.layers.length === 1 ? "layer" : "layers"),
          ),
        );
        list.append(b);
      }
      if (!list.childElementCount)
        list.append(
          el(
            "p",
            ui.query ? "No matches" : music ? "No songs yet" : "No effects yet",
            "hint",
          ),
        );
    };
    fill();
    search.oninput = () => {
      ui.query = search.value;
      fill();
    };
    side.append(search, list);
    if (item())
      side.append(
        box(
          "library-actions secondary",
          action("Rename", () => libraryAction("rename"), "sound-rename"),
          action(
            "Duplicate",
            () => libraryAction("duplicate"),
            "sound-duplicate",
          ),
        ),
      );
    if (baseRaw == null && currentKey == null)
      side.append(
        action(
          "Classic tracker",
          () => viewClassic(true),
          "sound-classic",
          "text-button",
        ),
      );
    return side;
  }
  async function reserve() {
    const result = await dialog(
      "Reserve voices for sound effects",
      (body) => {
        const controls = [];
        for (let v = 0; v < 14; v++) {
          const inSong = lib.songs.some((s) =>
              s.tracks.some((t) => t.voice === v),
            ),
            inFx = lib.effects.some((e) => e.layers.some((l) => l.voice === v));
          const c = check(
            voices[v] +
              (inSong ? " · music" : inFx ? " · assigned effect" : ""),
            lib.reserved.includes(v),
            () => {},
          );
          const n = c.querySelector("input");
          n.disabled = inSong || inFx;
          controls.push(n);
          body.append(c);
        }
        return () => {
          const allocated = controls.flatMap((n, i) => (n.checked ? [i] : []));
          for (const e of lib.effects) {
            for (const family of [
              [0, 1, 2, 3],
              [4, 5, 6],
              [7, 8, 9, 10, 11, 12],
              [13],
            ]) {
              if (
                e.layers.filter((l) => family.includes(l.voice)).length *
                  e.instances >
                allocated.filter((v) => family.includes(v)).length
              )
                throw Error(
                  "Reserve enough voices for " +
                    e.name +
                    " and its simultaneous instances.",
                );
            }
          }
          return allocated;
        };
      },
      "Apply reservation",
    );
    if (result) mutate(() => (lib.reserved = result));
  }
  function footer() {
    const f = box("sound-footer", el("strong", "Hardware usage"));
    for (const [label, ids] of [
      ["FM", [0, 1, 2, 3]],
      ["SSG", [4, 5, 6]],
      ["A", [7, 8, 9, 10, 11, 12]],
      ["B", [13]],
    ])
      f.append(
        el(
          "span",
          label +
            " " +
            (song()?.tracks.filter((t) => ids.includes(t.voice)).length || 0) +
            "/" +
            ids.length,
        ),
      );
    if (ui.mode === "effects" && effect())
      f.append(el("span", effect().layers.length + " effect layers"));
    f.append(
      action(
        lib.reserved.length + " voices reserved for SFX",
        reserve,
        "sound-reserve",
        "text-button",
      ),
    );
    return f;
  }
  function render() {
    if (!lib || isClassic || project.panel !== "audio") return;
    normalizeSelection();
    const focus = document.activeElement?.id;
    const left = sidebar(),
      work = box("sound-work"),
      ins = el("aside", undefined, "sound-inspector");
    ins.setAttribute("aria-label", "Audio inspector");
    if (ui.detail) ins.classList.add("expanded");
    const close = action(
      "Close inspector",
      () => {
        ui.detail = false;
        render();
      },
      null,
      "sound-inspector-close",
    );
    ins.append(close);
    if (!item())
      work.append(
        el(
          "h2",
          ui.mode === "music"
            ? "Create a song to start composing."
            : "Create a sound effect to add layers.",
          "sound-empty",
        ),
      );
    else if (ui.mode === "music") SoundMusic.draw(work, ins, api);
    else SoundEffects.draw(work, ins, api);
    const key = [ui.mode, item()?.command, ui.voice, ui.layer].join("/");
    const prev = root.querySelector(".sound-inspector"),
      same = prev?.dataset.view === key;
    const expanded = same
      ? new Map(
          [...prev.querySelectorAll("details")].map((d) => [
            d.querySelector("summary")?.textContent,
            d.open,
          ]),
        )
      : new Map();
    const scroll = same ? prev.scrollTop : 0;
    ins.dataset.view = key;
    for (const d of ins.querySelectorAll("details")) {
      const label = d.querySelector("summary")?.textContent;
      if (expanded.has(label)) d.open = expanded.get(label);
    }
    root.replaceChildren(left, work, ins, footer());
    ins.scrollTop = scroll;
    updateCursor();
    if (focus && focus !== "sound-play")
      $(focus)?.focus({ preventScroll: true });
  }
  const api = {
    ui,
    song,
    effect,
    item,
    pattern,
    track,
    layer,
    length,
    songSteps,
    effectMs,
    newTrack,
    newLayer,
    unique,
    patch,
    cut,
    askName,
    clone,
    get lib() {
      return lib;
    },
    get presets() {
      return presets;
    },
    mutate,
    render,
    play,
    stop,
    cursor,
    mixButton,
    active,
    waveFor,
    importWav,
    undo: () => restore(true),
    redo: () => restore(false),
    canUndo: () => undo.length > 0,
    canRedo: () => redo.length > 0,
    inspector: () => {
      ui.detail = !ui.detail;
      render();
    },
    game: async (withMusic) => {
      stop();
      persisted();
      const commands =
        ui.mode === "music"
          ? [song().command]
          : [
              ...(withMusic && song() ? [song().command] : []),
              effect().command,
            ];
      await Studio.auditionGame(commands);
    },
  };
  $("return-composer").onclick = safe(() => {
    classic.leave();
    currentKey = undefined;
    return viewClassic(false);
  });
  root.addEventListener("input", (e) => {
    if (e.target.matches("input[type=number],input[type=text]"))
      Studio.dirtyChanged();
  });
  window.addEventListener("resize", () => {
    for (const c of root.querySelectorAll("canvas")) c.repaint?.();
  });
  root.addEventListener(
    "keydown",
    safe((e) => {
      if (
        e.code === "Space" &&
        !e.repeat &&
        !["INPUT", "TEXTAREA", "SELECT", "BUTTON", "SUMMARY"].includes(
          e.target.tagName,
        )
      ) {
        e.preventDefault();
        return play();
      }
    }),
  );
  panels.audio = {
    show: load,
    focus: () => (isClassic ? classic.focus() : $("sound-play")?.focus()),
    stop: () => {
      stop(true);
      classic.stop();
    },
    flush: () => {
      if (isClassic) return classic.flush();
      if (
        root.contains(document.activeElement) &&
        document.activeElement.matches("input[type=number],input[type=text]")
      )
        document.activeElement.blur();
    },
    pendingNumber: () =>
      isClassic
        ? classic.pendingNumber()
        : root.contains(document.activeElement) &&
          document.activeElement.matches(
            "input[type=number],input[type=text]",
          ) &&
          document.activeElement.value !== document.activeElement.defaultValue,
    undo: () => restore(true),
    redo: () => restore(false),
    leave() {
      stop();
      if (isClassic) classic.leave();
    },
    reset() {
      serial++;
      stop();
      SoundEngine.reset();
      classic.reset();
      lib = null;
      assets.clear();
      waveCache.clear();
      mute.clear();
      solo.clear();
      undo = [];
      redo = [];
      isClassic = false;
      currentKey = undefined;
      ui.song = ui.effect = null;
      ui.mode = "music";
      ui.query = "";
      ui.layer = ui.block = 0;
      ui.gridPage = 0;
      ui.note = -1;
      ui.wave = false;
      root.hidden = false;
      $("classic-audio").hidden = true;
      root.replaceChildren();
    },
  };
})();
