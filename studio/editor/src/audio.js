"use strict";
(() => {
  const {
    $,
    project,
    panels,
    call,
    file,
    edit,
    encode,
    decode,
    element,
    button,
    safe,
    status,
  } = Studio;
  const path = "assets/audio.json",
    host = $("audio-body");
  const pitches = [
    "C",
    "C♯",
    "D",
    "D♯",
    "E",
    "F",
    "F♯",
    "G",
    "G♯",
    "A",
    "A♯",
    "B",
  ];
  const effectNames = ["Start", "Point", "Hit"];
  let score = null,
    defaults = null,
    raw = null,
    tab = "music",
    voice = 0,
    step = 0,
    effect = 0,
    octave = 4,
    mode = 0,
    context = null,
    transport = null;
  let past = [],
    future = [],
    ticket = 0;
  const name = (n) =>
    n === null ? "Rest" : pitches[n % 12] + (Math.floor(n / 12) - 1);
  function checked(s) {
    const range = (n, lo, hi) => Number.isInteger(n) && n >= lo && n <= hi;
    if (
      s?.schema !== 1 ||
      !range(s.bpm, 40, 300) ||
      typeof s.music_enabled !== "boolean" ||
      typeof s.looped !== "boolean" ||
      !Array.isArray(s.voices) ||
      s.voices.length !== 2 ||
      !Array.isArray(s.effects) ||
      s.effects.length !== 3 ||
      !s.voices.every(
        (v) =>
          range(v.volume, 0, 15) &&
          Array.isArray(v.steps) &&
          range(v.steps.length, 1, 64) &&
          v.steps.every((n) => n === null || range(n, 24, 96)),
      ) ||
      s.voices[0].steps.length !== s.voices[1].steps.length ||
      !s.effects.every(
        (f) =>
          range(f.note, 24, 96) &&
          range(f.volume, 0, 15) &&
          range(f.duration_ms, 20, 960),
      )
    )
      throw Error(
        "Invalid assets/audio.json. Open it in Code to correct the score, then return to Audio.",
      );
    return s;
  }
  async function load() {
    flushNumber();
    const token = ++ticket;
    const data = await file(path);
    if (token !== ticket) return;
    if (!defaults) defaults = await call("scoreDefaults");
    if (token !== ticket) return;
    if (score && raw === data) {
      render();
      return;
    }
    let source;
    try {
      source =
        data === null
          ? structuredClone(defaults)
          : checked(JSON.parse(decode(data)));
    } catch (error) {
      stop();
      raw = data;
      score = null;
      past = [];
      future = [];
      $("audition").disabled = true;
      host.replaceChildren(
        element("h2", "The score needs a correction"),
        element("p", error.message || "Invalid assets/audio.json"),
        button(
          "Edit assets/audio.json",
          async () => {
            await Studio.showPanel("code");
            await panels.code.locate(path, 1, 1);
          },
          { id: "edit-score-source" },
        ),
      );
      return;
    }
    raw = data;
    score = source;
    past = [];
    future = [];
    step = Math.min(step, source.voices[0].steps.length - 1);
    render();
  }
  function write(fn, startsMusic = false) {
    if (!score) return;
    const previous = JSON.stringify(score);
    fn();
    if (JSON.stringify(score) === previous) return;
    if (startsMusic && raw === null) score.music_enabled = true;
    past.push(raw);
    if (past.length > 80) past.shift();
    future = [];
    raw = encode(JSON.stringify(score, null, 2) + "\n");
    edit(path, raw);
    stop();
    syncScoreControls();
  }
  function syncScoreControls() {
    $("audio-undo").disabled = !past.length;
    $("audio-redo").disabled = !future.length;
    const enabled = $("music-enabled");
    if (enabled) enabled.checked = score.music_enabled;
  }
  function undo(back) {
    const source = back ? past : future,
      other = back ? future : past;
    if (!source.length) return;
    stop();
    other.push(raw);
    raw = source.pop();
    score = raw === null ? structuredClone(defaults) : JSON.parse(decode(raw));
    step = Math.min(step, score.voices[0].steps.length - 1);
    edit(path, raw);
    render();
  }
  const pitchHz = (n) =>
    125000 /
    Math.max(
      1,
      Math.min(4095, Math.round(125000 / (440 * 2 ** ((n - 69) / 12)))),
    );
  const amplitude = (v) => (v > 0 ? 0.1 * 10 ** (((v - 15) * 1.5) / 20) : 0);
  async function audioContext() {
    if (!context)
      context = new (window.AudioContext || window.webkitAudioContext)();
    if (context.state !== "running") await context.resume();
    return context;
  }
  function tone(n, volume, at, seconds, fade = false, group = null) {
    if (n === null || !volume) return;
    const osc = context.createOscillator(),
      gain = context.createGain();
    osc.type = "square";
    osc.frequency.value = pitchHz(n);
    const level = amplitude(volume);
    gain.gain.setValueAtTime(0, at);
    gain.gain.linearRampToValueAtTime(level, at + 0.001);
    if (fade)
      for (let i = 1; i < volume; i++)
        gain.gain.setValueAtTime(
          amplitude(volume - i),
          at + (seconds * i) / volume,
        );
    gain.gain.setValueAtTime(
      fade ? amplitude(1) : level,
      at + Math.max(0.002, seconds - 0.003),
    );
    gain.gain.linearRampToValueAtTime(0, at + seconds);
    osc.connect(gain);
    gain.connect(context.destination);
    osc.start(at);
    osc.stop(at + seconds + 0.003);
    group?.add(osc);
    osc.onended = () => {
      group?.delete(osc);
      osc.disconnect();
      gain.disconnect();
    };
  }
  function clearHead() {
    for (const node of host.querySelectorAll(".sounding"))
      node.classList.remove("sounding");
  }
  function stop() {
    mode++;
    if (transport) {
      clearInterval(transport.timer);
      for (const osc of transport.nodes) {
        try {
          osc.stop();
        } catch {}
      }
      transport = null;
    }
    clearHead();
    $("audition").textContent = "▶ Audition";
    $("audition").setAttribute("aria-pressed", "false");
  }
  async function audition() {
    if (!score) return;
    if (transport) {
      stop();
      return;
    }
    const id = ++mode;
    await audioContext();
    if (id !== mode || project.panel !== "audio") return;
    const nodes = new Set();
    let timer, t;
    if (tab === "effects") {
      const fx = score.effects[effect],
        at = context.currentTime + 0.015,
        seconds = fx.duration_ms / 1000;
      tone(fx.note, fx.volume, at, seconds, true, nodes);
      timer = setInterval(() => {
        if (context.currentTime >= at + seconds) stop();
      }, 30);
      t = { nodes, timer };
    } else {
      const dur = 15 / score.bpm,
        length = score.voices[0].steps.length,
        start = context.currentTime + 0.025;
      let index = 0,
        head = -1;
      function schedule() {
        const now = context.currentTime;
        while (
          start + index * dur < now + 0.12 &&
          (score.looped || index < length)
        ) {
          const at = start + index * dur;
          if (at >= now - 0.01)
            for (const track of score.voices)
              tone(
                track.steps[index % length],
                track.volume,
                Math.max(now, at),
                dur,
                false,
                nodes,
              );
          index++;
        }
        const indexNow = Math.floor((now - start) / dur);
        if (!score.looped && indexNow >= length) {
          stop();
          return;
        }
        if (indexNow >= 0 && indexNow % length !== head) {
          head = indexNow % length;
          clearHead();
          host
            .querySelectorAll(".step[data-step='" + head + "']")
            .forEach((n) => n.classList.add("sounding"));
        }
      }
      timer = setInterval(schedule, 32);
      t = { nodes, timer };
      schedule();
    }
    transport = t;
    $("audition").textContent = "■ Stop";
    $("audition").setAttribute("aria-pressed", "true");
  }
  function field(label, id, control) {
    const el = element("label", undefined, "field");
    el.htmlFor = id;
    el.append(element("span", label), control);
    control.id = id;
    return el;
  }
  function pendingNumber() {
    return host.querySelector("input[data-score-draft]");
  }
  function flushNumber() {
    const input = pendingNumber();
    if (!input) return;
    if (!Number.isInteger(input.valueAsNumber) || !input.validity.valid) {
      input.focus();
      throw Error(
        "Choose a whole number from " + input.min + " to " + input.max + ".",
      );
    }
    input.dispatchEvent(new Event("change"));
  }
  function number(id, label, value, min, max, change, inScore = true) {
    const input = element("input");
    input.type = "number";
    input.min = min;
    input.max = max;
    input.value = value;
    if (inScore)
      input.oninput = () => {
        const changed = input.value !== String(value);
        if (changed !== input.hasAttribute("data-score-draft")) {
          input.toggleAttribute("data-score-draft", changed);
          Studio.dirtyChanged();
        }
      };
    input.onchange = () => {
      const n = input.valueAsNumber;
      const wasPending = input.hasAttribute("data-score-draft");
      input.removeAttribute("data-score-draft");
      if (!Number.isInteger(n) || n < min || n > max) {
        input.value = value;
        if (wasPending) Studio.dirtyChanged();
        status("Choose a value from " + min + " to " + max, "error");
        return;
      }
      value = n;
      change(n);
      if (wasPending) Studio.dirtyChanged();
    };
    return field(label, id, input);
  }
  function check(id, label, value, change) {
    const input = element("input");
    input.type = "checkbox";
    input.checked = value;
    input.onchange = () => change(input.checked);
    return field(label, id, input);
  }
  function noteSelect(id, label, value, change, rests) {
    const select = element("select");
    if (rests) {
      const rest = element("option", "Rest");
      rest.value = "";
      select.append(rest);
    }
    for (let n = 24; n <= 96; n++) {
      const opt = element("option", name(n));
      opt.value = n;
      select.append(opt);
    }
    select.value = value === null ? "" : String(value);
    select.onchange = () =>
      change(select.value === "" ? null : Number(select.value));
    return field(label, id, select);
  }
  function selectStep(v, i, focus = false) {
    voice = v;
    step = i;
    render();
    if (focus) $("step-" + v + "-" + i).focus();
  }
  function setNote(n) {
    if (n !== null) octave = Math.floor(n / 12) - 1;
    write(() => {
      score.voices[voice].steps[step] = n;
    }, true);
    render();
  }
  function stepButton(v, i) {
    const track = score.voices[v],
      note = track.steps[i];
    const b = button("", () => selectStep(v, i, true), {
      id: "step-" + v + "-" + i,
      class: "step" + (v === voice && i === step ? " selected" : ""),
      "data-step": i,
      "data-beat": i % 4 === 0,
      "aria-pressed": v === voice && i === step,
      "aria-label":
        "Voice " + (v ? "C" : "B") + ", step " + (i + 1) + ", " + name(note),
    });
    b.tabIndex = v === voice && i === step ? 0 : -1;
    b.append(
      element("small", String(i + 1).padStart(2, "0")),
      element("span", note === null ? "—" : name(note)),
    );
    b.onkeydown = (e) => {
      if (
        [
          "ArrowLeft",
          "ArrowRight",
          "ArrowUp",
          "ArrowDown",
          "Backspace",
          "Delete",
        ].includes(e.key)
      ) {
        e.preventDefault();
        if (e.key === "Backspace" || e.key === "Delete") {
          setNote(null);
          $("step-" + v + "-" + i).focus();
        } else
          selectStep(
            e.key === "ArrowUp" ? 0 : e.key === "ArrowDown" ? 1 : v,
            Math.max(
              0,
              Math.min(
                track.steps.length - 1,
                i +
                  (e.key === "ArrowLeft" ? -1 : e.key === "ArrowRight" ? 1 : 0),
              ),
            ),
            true,
          );
      }
    };
    return b;
  }
  function stepLabel() {
    return "Voice " + (voice ? "C" : "B") + " · step " + (step + 1);
  }
  function resizePattern(n) {
    write(() => {
      for (const track of score.voices) {
        while (track.steps.length < n) track.steps.push(null);
        track.steps.length = n;
      }
      step = Math.min(step, n - 1);
    }, true);
    // Keep surviving controls in the DOM while a click or Tab commits the count.
    for (let v = 0; v < score.voices.length; v++) {
      const grid = $("steps-" + v);
      while (grid.childElementCount > n) grid.lastElementChild.remove();
      for (let i = grid.childElementCount; i < n; i++)
        grid.append(stepButton(v, i));
    }
    const selected = $("step-" + voice + "-" + step);
    selected.tabIndex = 0;
    selected.classList.add("selected");
    selected.setAttribute("aria-pressed", "true");
    const pitch = $("step-note");
    pitch.labels[0].querySelector("span").textContent = stepLabel();
    pitch.value = score.voices[voice].steps[step] ?? "";
  }
  function syncPiano() {
    host.querySelectorAll(".piano button").forEach((key, i) => {
      const n = (octave + 1) * 12 + i;
      key.setAttribute("aria-label", "Set " + name(n));
      key.disabled = n > 96;
    });
  }
  function tracker() {
    const bar = element("div", undefined, "inline-fields");
    bar.append(
      number("bpm", "Tempo (BPM)", score.bpm, 40, 300, (n) =>
        write(() => {
          score.bpm = n;
        }, true),
      ),
      number(
        "steps",
        "Steps",
        score.voices[0].steps.length,
        1,
        64,
        resizePattern,
      ),
    );
    host.append(bar);
    const flags = element("div", undefined, "inline-fields");
    flags.style.marginTop = "9px";
    flags.append(
      check("music-enabled", "Play music on boot", score.music_enabled, (v) =>
        write(() => {
          score.music_enabled = v;
        }),
      ),
      check("loop-song", "Loop", score.looped, (v) =>
        write(() => {
          score.looped = v;
        }, true),
      ),
    );
    host.append(flags);
    const grid = element("div", undefined, "tracker");
    for (let v = 0; v < 2; v++) {
      const track = score.voices[v],
        row = element("section", undefined, "track-row"),
        head = element("header");
      head.append(
        element("h3", v === 0 ? "Voice B · Lead" : "Voice C · Bass"),
        number("volume-" + v, "Volume", track.volume, 0, 15, (n) =>
          write(() => {
            track.volume = n;
          }, true),
        ),
      );
      const steps = element("div", undefined, "steps");
      steps.setAttribute("role", "group");
      steps.setAttribute("aria-label", "Voice " + (v ? "C" : "B") + " steps");
      steps.id = "steps-" + v;
      for (let i = 0; i < track.steps.length; i++)
        steps.append(stepButton(v, i));
      row.append(head, steps);
      grid.append(row);
    }
    host.append(grid);
    const controls = element("div", undefined, "inline-fields");
    controls.append(
      noteSelect(
        "step-note",
        stepLabel(),
        score.voices[voice].steps[step],
        setNote,
        true,
      ),
      number(
        "octave",
        "Octave",
        octave,
        1,
        7,
        (n) => {
          octave = n;
          syncPiano();
        },
        false,
      ),
    );
    host.append(controls);
    const keys = element("div", undefined, "piano");
    for (let k = 0; k < 12; k++) {
      const b = button(
        pitches[k],
        async () => {
          const n = (octave + 1) * 12 + k;
          setNote(n);
          await audioContext();
          tone(n, score.voices[voice].volume, context.currentTime + 0.01, 0.14);
        },
        {
          class: pitches[k].includes("♯") ? "sharp" : "natural",
        },
      );
      keys.append(b);
    }
    host.append(
      keys,
      element(
        "p",
        "Each step lasts one sixteenth note. Arrow keys select steps. Delete inserts a rest.",
        "hint",
      ),
    );
    syncPiano();
  }
  function effects() {
    const fx = score.effects[effect],
      menu = element("select");
    effectNames.forEach((n, i) => {
      const opt = element("option", n + " · 0x2" + i);
      opt.value = i;
      menu.append(opt);
    });
    menu.value = effect;
    menu.onchange = () => {
      stop();
      effect = Number(menu.value);
      render();
    };
    host.append(field("Game sound", "effect", menu));
    const controls = element("div", undefined, "inline-fields section-title");
    controls.append(
      noteSelect(
        "fx-note",
        "Pitch",
        fx.note,
        (n) =>
          write(() => {
            fx.note = n;
          }),
        false,
      ),
      number("fx-volume", "Volume", fx.volume, 0, 15, (n) =>
        write(() => {
          fx.volume = n;
        }),
      ),
      number("fx-duration", "Decay (ms)", fx.duration_ms, 20, 960, (n) =>
        write(() => {
          fx.duration_ms = n;
        }),
      ),
    );
    host.append(
      controls,
      element(
        "p",
        "Voice A plays this effect when the game sends its sound command.",
        "hint",
      ),
    );
  }
  function render() {
    $("audition").disabled = false;
    host.replaceChildren();
    const tabs = element("div", undefined, "toolbar");
    for (const t of ["music", "effects"])
      tabs.append(
        button(
          t === "music" ? "Music" : "Sound effects",
          () => {
            if (t !== tab) stop();
            tab = t;
            render();
          },
          { "aria-pressed": tab === t, id: "audio-" + t },
        ),
      );
    tabs.append(element("span", undefined, "spacer"));
    const back = button("Undo", () => undo(true), { id: "audio-undo" }),
      forth = button("Redo", () => undo(false), { id: "audio-redo" });
    tabs.append(back, forth);
    tabs.style.marginBottom = "15px";
    host.append(tabs);
    if (tab === "music") tracker();
    else effects();
    syncScoreControls();
  }
  $("audition").onclick = safe(audition);
  panels.audio = {
    show: load,
    pendingNumber,
    flush: flushNumber,
    focus: () =>
      (
        $("step-" + voice + "-" + step) ||
        $("effect") ||
        $("edit-score-source")
      )?.focus(),
    leave() {
      flushNumber();
      stop();
    },
    stop,
    undo: () => undo(true),
    redo: () => undo(false),
    reset() {
      stop();
      ticket++;
      score = null;
      raw = null;
      past = [];
      future = [];
      tab = "music";
      voice = step = effect = 0;
      octave = 4;
      host.replaceChildren();
    },
  };
})();
