"use strict";
const SoundEffects = (() => {
  const {
    el,
    box,
    action,
    field,
    select,
    input,
    check,
    details,
    dialog,
    canvas,
    line,
    waveform,
    voices,
    colors,
    pitch,
  } = SoundView;
  const fam = (v) => (v < 4 ? 0 : v < 7 ? 1 : v < 13 ? 2 : 3);
  const names = ["FM", "SSG", "ADPCM-A", "ADPCM-B"];
  function waveEditor(a, sample, cut, voice, layer = null) {
    const host = box("sample-editor"),
      controls = box("sample-values");
    let wave,
      scale,
      drag = null;
    if (!sample) {
      host.append(el("p", "Select or import a WAV sample.", "hint"));
      return host;
    }
    const checkCut = (key, val) => {
      const next = { ...cut, [key]: val },
        end = next.end_ms ?? wave.ms;
      if (next.start_ms >= end || end > wave.ms)
        throw Error(
          "The sample selection must contain at least one millisecond.",
        );
      const ms = end - next.start_ms;
      next.fade_in_ms = Math.min(ms, next.fade_in_ms);
      next.fade_out_ms = Math.min(ms, next.fade_out_ms);
      Object.assign(cut, next);
    };
    const apply = (key, val) => a.mutate(() => checkCut(key, val));
    const graph = canvas(
      "Sample waveform and trim handles",
      "sample-wave",
      (ctx, w, h) => {
        if (!wave) return;
        const start = (drag?.start ?? cut.start_ms) / wave.ms,
          end = (drag?.end ?? cut.end_ms ?? wave.ms) / wave.ms;
        const top = 24,
          height = h - top - 4;
        ctx.save();
        ctx.translate(0, top);
        ctx.fillStyle = "#1d1f25";
        ctx.fillRect(0, 0, w, height);
        ctx.fillStyle = "#3b3028";
        ctx.fillRect(start * w, 0, (end - start) * w, height);
        for (let n = 0; n <= 8; n++)
          line(ctx, (n * w) / 8, 0, (n * w) / 8, height, "#3c3d43");
        line(ctx, 0, height / 2, w, height / 2, "#5f5657");
        waveform(ctx, w, height, wave.pcm, 0, 1, "#66656c");
        ctx.save();
        ctx.beginPath();
        ctx.rect(start * w, 0, (end - start) * w, height);
        ctx.clip();
        waveform(ctx, w, height, wave.pcm, 0, 1, colors[voice], scale);
        ctx.restore();
        for (const x of [start, end]) {
          line(ctx, x * w, 0, x * w, height, "#edc06a", 2);
          ctx.fillStyle = "#edc06a";
          ctx.fillRect(Math.max(0, Math.min(w - 7, x * w - 3)), 0, 7, 8);
        }
        for (const [edge, ms, sign] of [
          [start, cut.fade_in_ms, 1],
          [end, cut.fade_out_ms, -1],
        ])
          if (ms) {
            line(
              ctx,
              edge * w,
              height / 2,
              (edge + (sign * ms) / wave.ms) * w,
              5,
              "#f4d395",
              2,
            );
          }
        ctx.restore();
        ctx.fillStyle = "#b8bbc2";
        ctx.font = "11px -apple-system,sans-serif";
        for (let i = 0; i < 5; i++)
          ctx.fillText(
            Math.round((wave.ms * i) / 5) + " ms",
            Math.max(2, (i * w) / 5),
            15,
          );
      },
      (phase, pos, e, c) => {
        if (!wave) return;
        const ms = Math.min(wave.ms, Math.round(pos.x * wave.ms)),
          end = cut.end_ms ?? wave.ms;
        if (phase === "down")
          drag = {
            which:
              Math.abs(ms - cut.start_ms) <= Math.abs(ms - end)
                ? "start"
                : "end",
            start: cut.start_ms,
            end,
          };
        if (drag && (phase === "move" || phase === "up")) {
          if (drag.which === "start")
            drag.start = Math.max(0, Math.min(drag.end - 1, ms));
          else drag.end = Math.max(drag.start + 1, ms);
          c.repaint();
        }
        if (phase === "up" && drag) {
          const d = drag;
          drag = null;
          apply(
            d.which === "start" ? "start_ms" : "end_ms",
            d.which === "start" ? d.start : d.end,
          );
        }
        if (phase === "cancel") {
          drag = null;
          c.repaint();
        }
      },
    );
    graph.id = "sample-waveform";
    const replace = SoundView.upload(
      "Replace sample…",
      ".wav",
      (f) => a.importWav(f, layer || a.track()),
      "replace-audio-sample",
    );
    host.append(box("sample-tools", replace), graph, controls);
    a.waveFor(sample)
      .then((w) => {
        if (!w) return;
        wave = w;
        scale = SoundView.treatment(w, cut);
        graph.repaint();
        const end = cut.end_ms ?? wave.ms;
        for (const [label, key, value, min, max] of [
          ["Start (ms)", "start_ms", cut.start_ms, 0, end - 1],
          ["End (ms)", "end_ms", end, cut.start_ms + 1, wave.ms],
          ["Fade in (ms)", "fade_in_ms", cut.fade_in_ms, 0, end - cut.start_ms],
          [
            "Fade out (ms)",
            "fade_out_ms",
            cut.fade_out_ms,
            0,
            end - cut.start_ms,
          ],
        ])
          controls.append(
            field(
              label,
              input(label, value, (x) => apply(key, x), {
                min,
                max,
                id: "cut-" + key,
              }),
            ),
          );
        const norm = action(
          "Normalize",
          () => apply("normalize", !cut.normalize),
          "sample-normalize",
        );
        norm.setAttribute("aria-pressed", cut.normalize);
        controls.append(norm);
        if (layer && voice === 13)
          controls.append(
            check(
              "Hardware repeat",
              cut.repeat,
              (x) => apply("repeat", x),
              "sample-repeat",
            ),
          );
        host.append(
          el(
            "p",
            sample.name +
              " · " +
              (wave.rate / 1000).toFixed(1) +
              " kHz source · " +
              (voice === 13
                ? "ADPCM-B · variable pitch"
                : "ADPCM-A · 18.5 kHz · fixed pitch · one-shot"),
            "sound-meta",
          ),
        );
      })
      .catch(Studio.showError);
    return host;
  }
  function envelope(a, l) {
    const pane = box("envelope-editor"),
      type = a.ui.env,
      tc = type === "pitch",
      top = tc ? 48 : 100,
      bottom = tc ? -48 : 0;
    let drag = null;
    const graph = canvas(
      tc ? "Pitch envelope" : "Volume envelope",
      "effect-envelope",
      (ctx, w, h) => {
        const points = drag?.points || l.envelope;
        for (let j = 0; j < 5; j++) {
          const y = 3 + (j * (h - 8)) / 4;
          line(ctx, 0, y, w, y, "#343640");
        }
        for (let i = 0; i <= 10; i++)
          line(ctx, (i * w) / 10, 0, (i * w) / 10, h, "#282c32");
        const xy = (p) => [
          3 + (p.at / 100) * (w - 6),
          4 + ((top - p[type]) / (top - bottom)) * (h - 8),
        ];
        const pts = points.map(xy);
        ctx.fillStyle = "#45302e";
        ctx.beginPath();
        ctx.moveTo(3, h);
        for (const [x, y] of pts) ctx.lineTo(x, y);
        ctx.lineTo(w - 3, h);
        ctx.fill();
        for (let i = 0; i < pts.length; i++) {
          const [x, y] = pts[i];
          if (i) line(ctx, ...pts[i - 1], x, y, colors[l.voice], 2);
          ctx.fillStyle = colors[l.voice];
          ctx.beginPath();
          ctx.arc(x, y, 4, 0, Math.PI * 2);
          ctx.fill();
        }
      },
      (phase, pos, e, c) => {
        const at = Math.round(pos.x * 100),
          value = Math.round(top - pos.y * (top - bottom));
        if (phase === "down") {
          const points = a.clone(l.envelope);
          let index = points.findIndex((p) => Math.abs(p.at - at) < 5);
          if (index < 0) {
            if (points.length >= 16)
              throw Error("An envelope holds up to 16 points.");
            index = points.findIndex((p) => p.at > at);
            if (index <= 0) return;
            const prev = points[index - 1],
              next = points[index],
              mix = (at - prev.at) / (next.at - prev.at);
            points.splice(index, 0, {
              at,
              volume: Math.round(
                prev.volume + (next.volume - prev.volume) * mix,
              ),
              pitch: Math.round(prev.pitch + (next.pitch - prev.pitch) * mix),
            });
          }
          drag = { points, index };
        }
        if (drag && phase !== "cancel") {
          const { points, index } = drag;
          points[index][type] = value;
          if (index > 0 && index < points.length - 1)
            points[index].at = Math.max(
              points[index - 1].at + 1,
              Math.min(points[index + 1].at - 1, at),
            );
          c.repaint();
          if (phase === "up") {
            drag = null;
            a.mutate(() => (l.envelope = points));
          }
        }
        if (phase === "cancel") {
          drag = null;
          c.repaint();
        }
      },
    );
    graph.id = "effect-envelope";
    pane.append(
      box(
        "sound-edit-heading",
        el("h2", l.name + " · Envelope"),
        select(
          "Envelope curve",
          [
            ["volume", "Volume"],
            ["pitch", "Pitch"],
          ],
          type,
          (x) => {
            a.ui.env = x;
            a.render();
          },
        ),
      ),
      graph,
    );
    const points = details("Envelope points");
    for (const [i, p] of l.envelope.entries()) {
      const row = box(
        "sound-pair",
        el("span", p.at + "%"),
        input(
          tc ? "Pitch offset" : "Volume",
          p[type],
          (x) => a.mutate(() => (p[type] = x)),
          { min: bottom, max: top },
        ),
      );
      if (i > 0 && i < l.envelope.length - 1)
        row.append(
          action("Remove", () => a.mutate(() => l.envelope.splice(i, 1))),
        );
      points.append(row);
    }
    pane.append(points);
    return pane;
  }
  function sourceOptions(a, e, l = null) {
    return a.lib.reserved
      .filter(
        (v) =>
          (v < 7 || a.lib.samples.length) &&
          (v === l?.voice || !e.layers.some((layer) => layer.voice === v)),
      )
      .map((v) => [v, names[fam(v)] + " · " + voices[v]]);
  }
  async function add(a) {
    const e = a.effect(),
      opts = sourceOptions(a, e);
    if (!opts.length)
      throw Error("Reserve another compatible voice or import a WAV sample.");
    const r = await dialog(
      "Add an effect layer",
      (b) => {
        const n = input(
          "Layer name",
          "Layer " + (e.layers.length + 1),
          () => {},
          { type: "text" },
        );
        n.required = true;
        n.maxLength = 64;
        const v = select("Layer voice", opts, opts[0][0], () => {});
        b.append(field("Name", n), field("Source", v));
        return () => [n.value.trim(), +v.value];
      },
      "Add layer",
    );
    if (r)
      a.mutate(() => {
        const layer = a.newLayer(...r);
        ensureInstances(a, e, [...e.layers, layer]);
        e.layers.push(layer);
        a.ui.layer = e.layers.length - 1;
      });
  }
  function ensureInstances(a, e, layers, count = e.instances) {
    for (let f = 0; f < 4; f++)
      if (
        layers.filter((l) => fam(l.voice) === f).length * count >
        a.lib.reserved.filter((v) => fam(v) === f).length
      )
        throw Error(
          "Reserve more " +
            names[f] +
            " voices or reduce simultaneous instances.",
        );
  }
  function timeline(a) {
    const e = a.effect(),
      ms = a.effectMs(),
      host = box(
        "effect-timeline",
        box(
          "sound-edit-heading",
          el("h2", "Layers"),
          action("+ Layer", () => add(a), "effect-add-layer"),
        ),
      );
    const axis = box("effect-axis");
    for (let n = 0; n < 6; n++)
      axis.append(el("span", Math.round((ms * n) / 6) + " ms"));
    host.append(box("effect-row", el("span"), axis));
    e.layers.forEach((l, i) => {
      const label = box(
        "arr-label",
        a.mixButton("M", e.command, l.voice),
        a.mixButton("S", e.command, l.voice),
      );
      const name = action(l.name + " · " + voices[l.voice], () => {
        a.ui.layer = i;
        a.render();
      });
      name.className = "track-name";
      name.style.setProperty("--voice", colors[l.voice]);
      label.append(name);
      label.dataset.gate = l.voice;
      const lane = box("effect-lane"),
        clip = el("button", undefined, "layer-clip");
      clip.type = "button";
      clip.dataset.effectLayer = i;
      clip.setAttribute("aria-label", "Select " + l.name);
      clip.setAttribute("aria-pressed", i === a.ui.layer);
      clip.style.left = (100 * l.offset_ms) / ms + "%";
      clip.style.width = (100 * l.duration_ms) / ms + "%";
      clip.style.setProperty("--voice", colors[l.voice]);
      if (!a.active(e.command, l.voice)) clip.classList.add("muted");
      let wave, scale;
      const graph = canvas(l.name + " layer", "layer-graph", (ctx, w, h) => {
        if (wave) {
          const from = l.cut.start_ms / wave.ms,
            to = (l.cut.end_ms ?? wave.ms) / wave.ms;
          const sample = a.lib.samples.find((s) => s.id === l.sample);
          const speed =
              l.voice === 13
                ? Math.min(3, 2 ** ((l.pitch - sample.root) / 12))
                : 1,
            ms = ((to - from) * wave.ms) / speed;
          const pw = (w * ms) / l.duration_ms,
            shown = Math.min(w, pw);
          if (pw > 0) {
            for (let x = 0; x < w; x += Math.max(1, pw)) {
              const width = Math.min(w - x, shown);
              ctx.save();
              ctx.translate(x, 0);
              waveform(
                ctx,
                width,
                h,
                wave.pcm,
                from,
                from + ((to - from) * width) / pw,
                colors[l.voice],
                scale,
              );
              ctx.restore();
              if (!l.cut.repeat) break;
            }
          }
        } else if (l.voice < 7) {
          const pts = l.envelope.map((p) => [
            (p.at * w) / 100,
            (1 - p.volume / 100) * (h - 5) + 2,
          ]);
          for (let j = 1; j < pts.length; j++)
            line(ctx, ...pts[j - 1], ...pts[j], colors[l.voice], 2);
        }
      });
      if (l.sample)
        a.waveFor(a.lib.samples.find((s) => s.id === l.sample))
          .then((w) => {
            wave = w;
            scale = w ? SoundView.treatment(w, l.cut) : null;
            graph.repaint();
          })
          .catch(Studio.showError);
      clip.append(graph);
      let down = null;
      clip.onpointerdown = (ev) => {
        down = { x: ev.clientX, w: lane.clientWidth, offset: l.offset_ms };
        clip.setPointerCapture(ev.pointerId);
      };
      clip.onpointerup = Studio.safe((ev) => {
        if (!down) return;
        const delta = ev.clientX - down.x;
        const offset = Math.round(
          Math.max(0, Math.min(30000, down.offset + (delta / down.w) * ms)),
        );
        down = null;
        if (Math.abs(delta) > 3) {
          a.ui.layer = i;
          a.mutate(() => (l.offset_ms = offset));
        }
      });
      clip.onclick = () => {
        a.ui.layer = i;
        a.render();
      };
      lane.append(clip, a.cursor("effect"));
      host.append(box("effect-row", label, lane));
    });
    return host;
  }
  function draw(work, ins, a) {
    const e = a.effect(),
      l = a.layer(),
      ui = a.ui;
    const clock = el("output", "0.000 s", "sound-time");
    clock.id = "sound-clock";
    work.append(
      box(
        "effect-title",
        el("h2", e.name),
        el("span", a.effectMs() + " ms", "sound-meta"),
      ),
      box(
        "sound-transport",
        action(
          ui.playing ? (ui.paused ? "Resume" : "Pause") : "▶ Play effect",
          () => a.play(),
          "sound-play",
          "primary",
        ),
        action("Stop", () => a.stop(true), "sound-stop"),
        clock,
        SoundMusic.tools(a),
      ),
      timeline(a),
    );
    if (l) {
      const sample = a.lib.samples.find((s) => s.id === l.sample);
      const edit = box("sound-edit");
      if (l.voice >= 7) {
        edit.append(
          box(
            "sound-edit-heading",
            el("h2", l.name + " · Sample editor"),
            el("span", "Trim", "sound-mode-label"),
          ),
          waveEditor(a, sample, l.cut, l.voice, l),
        );
      } else edit.append(envelope(a, l));
      work.append(edit);
      ins.append(
        el("h2", "Layer"),
        field(
          "Name",
          input("Layer name", l.name, (x) => a.mutate(() => (l.name = x)), {
            type: "text",
            id: "layer-name",
          }),
        ),
        field(
          "Source",
          select(
            "Layer source",
            sourceOptions(a, e, l),
            l.voice,
            (v) =>
              a.mutate(() => {
                const old = l.voice;
                l.voice = +v;
                l.sample =
                  l.voice >= 7 ? l.sample || a.lib.samples[0].id : null;
                if (l.voice >= 4 && l.voice < 7) l.instrument.pan = 3;
                if (l.voice !== 13) l.cut.repeat = false;
                if (old !== l.voice) ensureInstances(a, e, e.layers);
              }),
            "layer-source",
          ),
        ),
      );
      if (l.voice >= 7)
        ins.append(
          field(
            "Sample",
            select(
              "Layer sample",
              a.lib.samples.map((s) => [s.id, s.name]),
              l.sample,
              (x) =>
                a.mutate(() => {
                  l.sample = x;
                  l.cut = a.cut();
                }),
              "layer-sample",
            ),
          ),
        );
      else {
        ins.append(
          field(
            "MIDI pitch",
            input(
              "Layer MIDI pitch",
              l.pitch,
              (x) => a.mutate(() => (l.pitch = x)),
              { min: 0, max: 127 },
            ),
          ),
        );
        if (l.voice < 7) {
          const d = details(l.voice < 4 ? "FM instrument" : "SSG generator");
          SoundMusic.instrument(d, l, a);
          ins.append(d);
        }
      }
      if (l.voice === 13)
        ins.append(
          field(
            "MIDI pitch",
            input(
              "ADPCM-B pitch",
              l.pitch,
              (x) => a.mutate(() => (l.pitch = x)),
              { min: 0, max: 127 },
            ),
          ),
        );
      ins.append(
        SoundMusic.range("Volume", l.instrument.volume, (x) =>
          a.mutate(() => (l.instrument.volume = x)),
        ),
        SoundMusic.pan(l.instrument, l.voice, a),
        box(
          "sound-pair",
          field(
            "Offset (ms)",
            input(
              "Layer offset",
              l.offset_ms,
              (x) => a.mutate(() => (l.offset_ms = x)),
              { min: 0, max: 30000, id: "layer-offset" },
            ),
          ),
          field(
            "Length (ms)",
            input(
              "Layer duration",
              l.duration_ms,
              (x) => a.mutate(() => (l.duration_ms = x)),
              { min: 1, max: 30000, id: "layer-duration" },
            ),
          ),
        ),
        action(
          "Remove layer",
          () => a.mutate(() => e.layers.splice(ui.layer, 1)),
          null,
          "text-button",
        ),
      );
    }
    ins.append(
      el("h2", "Effect playback"),
      field(
        "Priority",
        select(
          "Effect priority",
          [
            [0, "Low"],
            [1, "Normal"],
            [2, "High"],
            [3, "Critical"],
          ],
          e.priority,
          (x) => a.mutate(() => (e.priority = +x)),
          "effect-priority",
        ),
      ),
      field(
        "Max instances",
        input(
          "Maximum instances",
          e.instances,
          (x) =>
            a.mutate(() => {
              ensureInstances(a, e, e.layers, x);
              e.instances = x;
            }),
          { min: 1, max: 6, id: "effect-instances" },
        ),
      ),
    );
    if (a.lib.songs.length) {
      ins.append(
        el("h2", "In-game audition"),
        field(
          "Music",
          select(
            "Audition song",
            a.lib.songs.map((s) => [s.id, s.name]),
            a.song()?.id,
            (x) => {
              ui.song = x;
              ui.block = 0;
              a.render();
            },
            "effect-music",
          ),
        ),
        action("Listen with music", () => a.play(true), "effect-with-music"),
        action(
          "Test in game",
          () => a.game(true),
          "sound-in-game",
          "sound-accent",
        ),
      );
    } else
      ins.append(
        action(
          "Test in game",
          () => a.game(false),
          "sound-in-game",
          "sound-accent",
        ),
      );
    ins.append(
      el("h2", "Voice allocation"),
      el(
        "p",
        e.layers.map((l) => voices[l.voice]).join(" · ") ||
          "No assigned layers",
        "sound-meta",
      ),
    );
  }
  return { draw, waveEditor };
})();
