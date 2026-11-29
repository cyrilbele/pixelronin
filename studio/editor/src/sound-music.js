"use strict";
const SoundMusic = (() => {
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
    voices,
    colors,
    pitch,
  } = SoundView;
  function setBtn(b, pressed) {
    b.setAttribute("aria-pressed", pressed);
    return b;
  }
  const range = (name, val, fn, max = 100) =>
    field(
      name,
      box(
        "sound-range",
        input(name, val, fn, { type: "range", min: 0, max }),
        el("output", String(val)),
      ),
    );
  function pan(i, v, a) {
    return v >= 4 && v < 7
      ? el("p", "Shared mono output", "sound-meta")
      : field(
          "Output",
          select(
            "Output",
            [
              [1, "Left"],
              [3, "Both"],
              [2, "Right"],
            ],
            i.pan,
            (n) => a.mutate(() => (i.pan = +n)),
          ),
        );
  }
  function instrument(ins, t, a) {
    const i = t.instrument,
      v = t.voice;
    const family =
      v < 4
        ? "FM · four operators"
        : v < 7
          ? "SSG · square wave"
          : v < 13
            ? "ADPCM-A · fixed pitch"
            : "ADPCM-B · variable pitch";
    ins.append(el("h2", "Instrument"), el("p", family, "sound-meta"));
    if (v < 4) {
      const presets = a.presets;
      ins.append(
        field(
          "Preset",
          select(
            "Instrument preset",
            [...new Set([i.preset, ...Object.keys(presets)])],
            i.preset,
            (name) =>
              a.mutate(() => {
                const p = presets[name];
                if (!p) return;
                const { volume, pan } = i;
                Object.assign(i, a.clone(p), { volume, pan });
              }),
            "sound-preset",
          ),
        ),
      );
      ins.append(
        canvas("FM envelope settings", "fm-envelope", (ctx, w, h) => {
          const x = 8 + ((31 - i.attack) / 31) * w * 0.32,
            rel = w * 0.25 + (i.release / 15) * w * 0.18;
          const pts = [
            [3, h - 5],
            [x, 7],
            [w * 0.5, h * 0.4],
            [w - rel, h * 0.4],
            [w - 4, h - 4],
          ];
          ctx.beginPath();
          ctx.moveTo(3, h);
          for (const [a, b] of pts) ctx.lineTo(a, b);
          ctx.lineTo(w - 3, h);
          ctx.closePath();
          ctx.fillStyle = "#48302e";
          ctx.fill();
          for (let n = 1; n < pts.length; n++)
            line(ctx, ...pts[n - 1], ...pts[n], colors[v], 2);
        }),
      );
      ins.append(
        range("Brightness", i.brightness, (x) =>
          a.mutate(() => (i.brightness = x)),
        ),
        range("Attack", i.attack, (x) => a.mutate(() => (i.attack = x)), 31),
        range("Release", i.release, (x) => a.mutate(() => (i.release = x)), 15),
      );
      const adv = details(
        "Advanced FM",
        field(
          "Algorithm",
          select(
            "FM algorithm",
            Array.from({ length: 8 }, (_, n) => [n, n + 1]),
            i.algorithm,
            (n) => a.mutate(() => (i.algorithm = +n)),
          ),
        ),
        range(
          "Feedback",
          i.feedback,
          (x) => a.mutate(() => (i.feedback = x)),
          7,
        ),
      );
      for (const [n, op] of i.operators.entries())
        adv.append(
          el("h3", "Operator " + (n + 1)),
          box(
            "sound-pair",
            field(
              "Multiple",
              input(
                "Operator " + (n + 1) + " multiple",
                op.multiple,
                (x) => a.mutate(() => (op.multiple = x)),
                { min: 0, max: 15 },
              ),
            ),
            field(
              "Level",
              input(
                "Operator " + (n + 1) + " attenuation",
                op.level,
                (x) => a.mutate(() => (op.level = x)),
                { min: 0, max: 127 },
              ),
            ),
          ),
        );
      ins.append(adv);
    } else if (v >= 7) {
      ins.append(
        field(
          "Sample",
          select(
            "Instrument sample",
            a.lib.samples.map((s) => [s.id, s.name]),
            t.sample,
            (id) => a.mutate(() => (t.sample = id)),
            "sound-track-sample",
          ),
        ),
      );
      const s = a.lib.samples.find((s) => s.id === t.sample);
      if (v === 13 && s)
        ins.append(
          field(
            "Root MIDI note",
            input(
              "Sample root pitch",
              s.root,
              (n) => a.mutate(() => (s.root = n)),
              { min: 0, max: 127 },
            ),
          ),
          check("Hardware repeat", s.edit.repeat, (yes) =>
            a.mutate(() => {
              if (
                yes &&
                a.lib.songs.some((song) =>
                  song.tracks.some(
                    (t) => t.voice >= 7 && t.voice < 13 && t.sample === s.id,
                  ),
                )
              )
                throw Error(
                  "ADPCM-A shares this WAV. Use a separate sample for repeating ADPCM-B.",
                );
              s.edit.repeat = yes;
            }),
          ),
        );
    } else
      ins.append(
        field(
          "Generator",
          select(
            "SSG generator",
            [
              ["tone", "Square wave"],
              ["noise", "Noise"],
              ["tone-noise", "Square + noise"],
            ],
            i.ssg || "tone",
            (x) => a.mutate(() => (i.ssg = x)),
          ),
        ),
        field(
          "Shared noise period",
          input(
            "Shared noise period",
            a.lib.noise_period || 16,
            (x) => a.mutate(() => (a.lib.noise_period = x)),
            { min: 1, max: 31 },
          ),
        ),
      );
    ins.append(
      range("Volume", i.volume, (x) => a.mutate(() => (i.volume = x))),
      pan(i, v, a),
    );
  }
  function tools(a) {
    const back = action("Undo", a.undo, "sound-undo"),
      next = action("Redo", a.redo, "sound-redo");
    back.disabled = !a.canUndo();
    next.disabled = !a.canRedo();
    return box(
      "sound-tools",
      back,
      next,
      action("Inspector", a.inspector, "sound-inspector-toggle"),
    );
  }
  function tracks(a) {
    return a.song().tracks;
  }
  async function addTrack(a) {
    const options = voices
      .map((n, i) => [i, n])
      .filter(
        ([v]) =>
          !a.lib.reserved.includes(v) &&
          !tracks(a).some((t) => t.voice === v) &&
          (v < 7 || a.lib.samples.length),
      );
    if (!options.length)
      throw Error(
        "All compatible music voices are assigned. Import a WAV or change voice reservations.",
      );
    const result = await dialog(
      "Add a track",
      (b) => {
        const n = input(
          "Track name",
          "Track " + (tracks(a).length + 1),
          () => {},
          { type: "text" },
        );
        n.required = true;
        n.maxLength = 64;
        const v = select("Hardware voice", options, options[0][0], () => {});
        b.append(field("Name", n), field("Hardware voice", v));
        return () => [n.value.trim(), +v.value];
      },
      "Add track",
    );
    if (result)
      a.mutate(() => {
        tracks(a).push(a.newTrack(...result));
        a.ui.voice = result[1];
        a.ui.note = -1;
        a.ui.wave = false;
      });
  }
  async function blockAction(action, a) {
    const song = a.song(),
      ui = a.ui,
      p = a.pattern();
    if (!action) return;
    if (action === "new") {
      const value = await dialog(
        "New arrangement block",
        (b) => {
          const n = input("Block name", "", () => {}, { type: "text" });
          n.required = true;
          n.maxLength = 64;
          const bars = input("Measures", 2, () => {}, { min: 1, max: 64 });
          b.append(field("Name", n), field("Measures", bars));
          return () => [n.value.trim(), +bars.value];
        },
        "Add block",
      );
      if (value)
        a.mutate(() => {
          if (song.patterns.length >= 64 || song.order.length >= 128)
            throw Error("The song has reached its block limit.");
          const id = a.unique(value[0], song.patterns);
          song.patterns.push({
            id,
            name: value[0],
            bars: value[1],
            steps: null,
            notes: [],
          });
          song.order.splice(++ui.block, 0, id);
          ui.note = -1;
        });
    } else if (action === "rename") {
      const n = await a.askName("Rename block", p.name);
      if (n) a.mutate(() => (p.name = n));
    } else if (action === "remove") {
      a.mutate(() => {
        if (song.order.length === 1)
          throw Error("Keep at least one arrangement block.");
        song.order.splice(ui.block, 1);
        ui.note = -1;
      });
    } else if (action === "left" || action === "right") {
      const to = ui.block + (action === "left" ? -1 : 1);
      if (to >= 0 && to < song.order.length)
        a.mutate(() => {
          [song.order[to], song.order[ui.block]] = [
            song.order[ui.block],
            song.order[to],
          ];
          ui.block = to;
        });
    } else if (action.startsWith("use:"))
      a.mutate(() => {
        if (song.order.length >= 128)
          throw Error("The arrangement already has 128 blocks.");
        song.order.splice(++ui.block, 0, action.slice(4));
        ui.note = -1;
      });
  }
  function arrangement(a) {
    const s = a.song(),
      p = a.pattern(),
      ui = a.ui,
      total = a.songSteps();
    const header = box("arr-row");
    header.append(box("arr-label", el("strong", "Arrangement")));
    const ruler = box("arr-ruler");
    for (
      let bar = 0, count = Math.ceil(total / (s.beats * 4));
      bar < count;
      bar++
    ) {
      if (bar < 16 || count <= 32 || bar % Math.ceil(count / 16) === 0) {
        const n = el("span", String(bar + 1));
        n.style.left = ((bar * s.beats * 4) / total) * 100 + "%";
        ruler.append(n);
      }
    }
    header.append(ruler);
    const blocks = select(
      "Arrangement actions",
      [
        ["", "Blocks…"],
        ["new", "New block…"],
        ["rename", "Rename block…"],
        ["left", "Move block left"],
        ["right", "Move block right"],
        ["remove", "Remove occurrence"],
        ...s.patterns.map((p) => ["use:" + p.id, "Reuse " + p.name]),
      ],
      "",
      (x) => blockAction(x, a),
      "sound-block-menu",
    );
    const main = box("arrangement", header),
      names = box(
        "arr-row",
        box(
          "arr-label",
          action("+ Track", () => addTrack(a), "sound-add-track"),
          blocks,
        ),
      ),
      titles = box("arr-clips");
    const selectBlock = (i, v) => {
      ui.block = i;
      ui.gridPage = 0;
      if (v !== undefined) ui.voice = v;
      ui.note = -1;
      ui.wave = false;
      a.render();
    };
    for (const [j, id] of s.order.entries()) {
      const pp = s.patterns.find((b) => b.id === id);
      const b = action(pp.name, () => selectBlock(j));
      b.style.flex = a.length(pp) + " 1 0";
      b.className = "block-title";
      b.dataset.block = j;
      b.setAttribute("aria-pressed", j === ui.block);
      titles.append(b);
    }
    names.append(titles);
    main.append(names);
    for (const t of s.tracks) {
      const row = box("arr-row");
      const label = box(
        "arr-label",
        a.mixButton("M", s.command, t.voice),
        a.mixButton("S", s.command, t.voice),
      );
      label.dataset.gate = t.voice;
      const tag = action(t.name, () => selectBlock(ui.block, t.voice));
      tag.className = "track-name";
      tag.style.setProperty("--voice", colors[t.voice]);
      label.append(tag, el("small", voices[t.voice]));
      const clips = box("arr-clips");
      for (const [j, id] of s.order.entries()) {
        const pp = s.patterns.find((b) => b.id === id),
          notes = pp.notes.filter((n) => n.voice === t.voice);
        const clip = action("", () => selectBlock(j, t.voice));
        clip.dataset.track = t.voice;
        clip.dataset.block = j;
        clip.setAttribute(
          "aria-label",
          t.name + " · " + pp.name + " · block " + (j + 1),
        );
        clip.className = "arr-clip";
        clip.style.flex = a.length(pp) + " 1 0";
        clip.style.setProperty("--voice", colors[t.voice]);
        if (!a.active(s.command, t.voice)) clip.classList.add("muted");
        clip.setAttribute(
          "aria-current",
          t.voice === ui.voice && j === ui.block,
        );
        clip.append(
          canvas(t.name + " notes", "mini-notes", (ctx, w, h) => {
            ctx.fillStyle = colors[t.voice];
            let min = 128,
              max = 0;
            notes.forEach((n) => {
              min = Math.min(min, n.pitch);
              max = Math.max(max, n.pitch);
            });
            for (const n of notes) {
              const x = (n.step / a.length(pp)) * w,
                y =
                  t.voice >= 7 && t.voice < 13
                    ? h * 0.75
                    : h -
                      7 -
                      ((n.pitch - min) / Math.max(8, max - min)) * (h - 15);
              ctx.fillRect(
                x,
                y,
                Math.max(2, (n.length / a.length(pp)) * w - 1),
                t.voice >= 7 && t.voice < 13
                  ? -Math.max(3, (n.velocity / 127) * h * 0.55)
                  : 2.3,
              );
            }
          }),
        );
        clips.append(clip);
      }
      clips.append(a.cursor("song"));
      row.append(label, clips);
      main.append(row);
    }
    return main;
  }
  function gridWindow(a) {
    const steps = a.length(a.pattern()),
      perBar = a.song().beats * 4;
    const perPage = 4 * perBar,
      pages = Math.ceil(steps / perPage);
    const first = Math.min(a.ui.gridPage, pages - 1) * perPage;
    return {
      first,
      count: Math.min(steps - first, perPage),
      perBar,
      perPage,
      pages,
    };
  }
  function gridRuler(a) {
    const { first, count, perBar, pages } = gridWindow(a);
    const measure = Math.floor(first / perBar);
    const row = box("sound-grid-ruler");
    if (pages > 1)
      row.append(
        select(
          "Measures in view",
          Array.from({ length: pages }, (_, i) => [
            i,
            "Bars " + (i * 4 + 1) + "–" + Math.min(a.pattern().bars, i * 4 + 4),
          ]),
          Math.floor(measure / 4),
          (v) => {
            a.ui.gridPage = +v;
            a.ui.note = -1;
            a.render();
          },
          "sound-grid-page",
        ),
      );
    else row.append(el("span", "Bar"));
    const ticks = box("grid-bar-ticks");
    const preceding = a
      .song()
      .order.slice(0, a.ui.block)
      .reduce(
        (sum, id) => sum + a.length(a.song().patterns.find((p) => p.id === id)),
        0,
      );
    for (let n = 0; n < count; n += perBar) {
      const tick = el(
        "span",
        String(Math.floor((preceding + first + n) / perBar) + 1),
      );
      tick.style.left = (n * 100) / count + "%";
      ticks.append(tick);
    }
    row.append(ticks);
    return row;
  }
  function piano(a) {
    const p = a.pattern(),
      s = a.song(),
      t = a.track(),
      ui = a.ui,
      nSteps = a.length(p),
      isDrum = t.voice >= 7 && t.voice < 13,
      drumTracks = s.tracks.filter((t) => t.voice >= 7 && t.voice < 13),
      rows = isDrum ? drumTracks.length : Math.min(25, 128 - ui.octave * 12);
    const bottom = ui.octave * 12,
      top = Math.min(127, bottom + 24),
      sidebar = isDrum ? 78 : 43;
    const { first, count } = gridWindow(a);
    let drag = null;
    const chart = canvas(
      isDrum ? "Drum grid" : "Piano roll",
      "note-grid",
      (ctx, w, h) => {
        const sw = Math.min(sidebar, w * 0.26),
          gw = w - sw,
          rh = h / rows;
        ctx.font = "11px -apple-system, sans-serif";
        for (let row = 0; row < rows; row++) {
          const n = top - row,
            black = !isDrum && [1, 3, 6, 8, 10].includes(n % 12);
          const y = row * rh;
          ctx.fillStyle = black ? "#1a1c22" : "#22252b";
          ctx.fillRect(sw, y, gw, rh);
          ctx.fillStyle = isDrum ? "#25232c" : "#ddd8d1";
          ctx.fillRect(0, y, sw - 1, rh);
          if (black) {
            ctx.fillStyle = "#303238";
            ctx.fillRect(0, y, sw * 0.66, rh);
          } else line(ctx, 0, y, sw - 2, y, "#6a6766");
          if (isDrum || n % 12 === 0) {
            ctx.fillStyle = isDrum ? "#e0cfea" : "#101218";
            ctx.fillText(
              isDrum ? voices[drumTracks[row].voice] : pitch(n),
              4,
              Math.min(h - 1, y + Math.max(8, rh * 0.72)),
            );
          }
          line(ctx, sw, y, w, y, "#30323a");
        }
        for (let j = 0; j <= count; j++) {
          const x = sw + (j / count) * gw;
          line(
            ctx,
            x,
            0,
            x,
            h,
            j % (s.beats * 4) === 0
              ? "#63616b"
              : j % 4 === 0
                ? "#444650"
                : "#2c2f37",
          );
        }
        ctx.save();
        ctx.beginPath();
        ctx.rect(sw, 0, gw, h);
        ctx.clip();
        for (const [idx, n] of p.notes.entries()) {
          const row = isDrum
            ? drumTracks.findIndex((t) => t.voice === n.voice)
            : n.voice === t.voice
              ? top - n.pitch
              : -1;
          if (row < 0 || row >= rows) continue;
          const active = drag?.index === idx && drag.preview ? drag.preview : n;
          const y = (isDrum ? row : top - active.pitch) * rh + 1,
            x = sw + ((active.step - first) / count) * gw;
          ctx.fillStyle = colors[n.voice];
          const width = Math.max(3, (active.length / count) * gw - 1);
          ctx.fillRect(x, y, width, Math.max(3, rh - 2));
          if (idx === ui.note) {
            ctx.strokeStyle = "#fff0d9";
            ctx.strokeRect(x + 0.5, y + 0.5, width - 1, Math.max(2, rh - 3));
          }
        }
        ctx.restore();
      },
      (phase, pos, e, c) => {
        const sw = Math.min(sidebar, pos.w * 0.26);
        if (pos.px < sw && phase === "down") return;
        const step =
            first +
            Math.max(
              0,
              Math.min(
                count - 1,
                Math.floor(((pos.px - sw) / (pos.w - sw)) * count),
              ),
            ),
          row = Math.min(rows - 1, Math.floor(pos.y * rows)),
          nPitch = top - row,
          v = isDrum ? drumTracks[row].voice : t.voice;
        if (phase === "down") {
          const idx = p.notes.findIndex(
            (n) =>
              n.voice === v &&
              (isDrum || n.pitch === nPitch) &&
              step >= n.step &&
              step < n.step + n.length,
          );
          if (idx >= 0) {
            ui.note = idx;
            const n = p.notes[idx];
            drag = {
              index: idx,
              start: step,
              resize:
                !isDrum &&
                first + ((pos.px - sw) / (pos.w - sw)) * count >
                  n.step + n.length - 0.4,
              preview: { ...n },
            };
            if (isDrum && ui.tool === "draw") drag.remove = true;
          } else if (ui.tool === "draw") {
            drag = {
              fresh: true,
              voice: v,
              pitch: isDrum ? 60 : nPitch,
              start: step - (step % ui.grid),
            };
          } else {
            ui.note = -1;
            drag = null;
          }
          c.repaint();
        }
        if (
          (phase === "move" || phase === "up") &&
          drag?.preview &&
          !drag.remove
        ) {
          const n = p.notes[drag.index],
            delta = step - drag.start;
          drag.preview = drag.resize
            ? {
                ...n,
                length: Math.max(
                  1,
                  Math.min(nSteps - n.step, n.length + delta),
                ),
              }
            : {
                ...n,
                step: Math.max(
                  0,
                  Math.min(
                    nSteps - n.length,
                    n.step + Math.round(delta / ui.grid) * ui.grid,
                  ),
                ),
                pitch: isDrum ? n.pitch : nPitch,
              };
          c.repaint();
        }
        if (phase === "up") {
          const d = drag;
          drag = null;
          if (d?.fresh) {
            const note = {
              voice: d.voice,
              step: d.start,
              length: Math.min(
                nSteps - d.start,
                Math.max(ui.grid, step - d.start + 1),
              ),
              pitch: d.pitch,
              velocity: 104,
            };
            a.mutate(() => {
              putNote(p, note, -1);
              ui.note = p.notes.length - 1;
              ui.voice = note.voice;
            });
          } else if (d?.remove)
            a.mutate(() => {
              p.notes.splice(d.index, 1);
              ui.note = -1;
            });
          else if (d?.preview) a.mutate(() => putNote(p, d.preview, d.index));
          else a.render();
        }
        if (phase === "cancel") {
          drag = null;
          c.repaint();
        }
      },
    );
    chart.id = "sound-note-grid";
    chart.onkeydown = Studio.safe((e) => {
      const n = p.notes[ui.note];
      if (!n) return;
      if (["Backspace", "Delete"].includes(e.key)) {
        e.preventDefault();
        a.mutate(() => {
          p.notes.splice(ui.note, 1);
          ui.note = -1;
        });
      } else if (
        ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(e.key)
      ) {
        e.preventDefault();
        const next = { ...n };
        if (e.key === "ArrowUp") next.pitch = Math.min(127, n.pitch + 1);
        if (e.key === "ArrowDown") next.pitch = Math.max(0, n.pitch - 1);
        if (e.key === "ArrowLeft") next.step = Math.max(0, n.step - ui.grid);
        if (e.key === "ArrowRight")
          next.step = Math.min(nSteps - n.length, n.step + ui.grid);
        a.mutate(() => putNote(p, next, ui.note));
      }
    });
    const head = a.cursor("pattern");
    head.dataset.first = first;
    head.dataset.count = count;
    const playfield = box("grid-playfield", head);
    playfield.style.left = sidebar + "px";
    return box("note-surface", chart, playfield);
  }
  function putNote(p, n, idx) {
    if (
      p.notes.some(
        (m, j) =>
          j !== idx &&
          m.voice === n.voice &&
          m.step < n.step + n.length &&
          n.step < m.step + m.length,
      )
    )
      throw Error(
        "This voice already plays at that step. Use another chip voice for a chord.",
      );
    if (idx < 0) p.notes.push(n);
    else p.notes[idx] = n;
  }
  function velocity(a) {
    const { first, count } = gridWindow(a);
    const p = a.pattern(),
      v = a.track().voice,
      notes = p.notes
        .filter(
          (n) => n.voice === v && n.step >= first && n.step < first + count,
        )
        .sort((x, y) => x.step - y.step);
    return canvas(
      "Note velocities",
      "velocity-lane",
      (ctx, w, h) => {
        ctx.fillStyle = "#1b1d23";
        ctx.fillRect(0, 0, w, h);
        const pts = notes.map((n) => [
          ((n.step - first) / count) * w,
          h - 3 - ((h - 8) * n.velocity) / 127,
        ]);
        if (pts.length) {
          ctx.beginPath();
          ctx.moveTo(pts[0][0], h);
          for (const [x, y] of pts) ctx.lineTo(x, y);
          ctx.lineTo(pts.at(-1)[0], h);
          ctx.fillStyle = "#503330";
          ctx.fill();
        }
        for (let i = 0; i < pts.length; i++) {
          const [x, y] = pts[i];
          if (i) line(ctx, ...pts[i - 1], x, y, colors[v]);
          ctx.fillStyle = colors[v];
          ctx.beginPath();
          ctx.arc(x, y, 2.6, 0, Math.PI * 2);
          ctx.fill();
        }
      },
      (phase, pos) => {
        if (phase !== "up" || !notes.length) return;
        const n = notes.reduce((best, n) =>
          Math.abs(n.step - (first + pos.x * count)) <
          Math.abs(best.step - (first + pos.x * count))
            ? n
            : best,
        );
        a.mutate(() => {
          n.velocity = Math.max(1, Math.round((1 - pos.y) * 127));
          a.ui.note = p.notes.indexOf(n);
        });
      },
    );
  }
  function noteFields(a) {
    const p = a.pattern(),
      idx = a.ui.note,
      n = p.notes[idx];
    if (!n) return null;
    const change = (key, x) =>
      a.mutate(() => {
        const next = { ...n, [key]: x };
        if (next.step + next.length > a.length(p))
          throw Error("The note extends beyond the block.");
        putNote(p, next, idx);
      });
    const d = details(
      "Selected note",
      field(
        "Pitch",
        input("Note pitch", n.pitch, (x) => change("pitch", x), {
          min: 0,
          max: 127,
        }),
      ),
      field(
        "Step",
        input("Note step", n.step + 1, (x) => change("step", x - 1), {
          min: 1,
          max: a.length(p),
        }),
      ),
      field(
        "Length",
        input("Note length", n.length, (x) => change("length", x), {
          min: 1,
          max: a.length(p),
        }),
      ),
      field(
        "Velocity",
        input("Note velocity", n.velocity, (x) => change("velocity", x), {
          min: 1,
          max: 127,
        }),
      ),
      action(
        "Delete note",
        () =>
          a.mutate(() => {
            p.notes.splice(idx, 1);
            a.ui.note = -1;
          }),
        "sound-delete-note",
      ),
    );
    d.open = true;
    return d;
  }
  function draw(work, ins, a) {
    const s = a.song(),
      p = a.pattern(),
      t = a.track(),
      ui = a.ui;
    const play = action(
        ui.playing ? (ui.paused ? "Resume" : "Pause") : "▶ Play",
        () => a.play(),
        "sound-play",
        "primary",
      ),
      clock = el("output", "001:01", "sound-time");
    clock.id = "sound-clock";
    const transport = box(
      "sound-transport",
      play,
      action("Stop", () => a.stop(true), "sound-stop"),
      field(
        "BPM",
        input("Song tempo", s.bpm, (x) => a.mutate(() => (s.bpm = x)), {
          min: 40,
          max: 300,
          id: "song-bpm",
        }),
      ),
      select(
        "Time signature",
        Array.from({ length: 12 }, (_, i) => [i + 1, i + 1 + "/4"]),
        s.beats,
        (x) =>
          a.mutate(() => {
            if (
              s.patterns.some(
                (p) =>
                  p.notes.some((n) => n.step + n.length > p.bars * 4 * +x) ||
                  p.steps > p.bars * 4 * +x,
              )
            )
              throw Error(
                "Shorten the block's notes before reducing its meter.",
              );
            s.beats = +x;
          }),
        "song-meter",
      ),
      clock,
      check(
        "Loop",
        s.looped,
        (x) => a.mutate(() => (s.looped = x)),
        "song-loop",
      ),
      tools(a),
    );
    work.append(transport, arrangement(a));
    if (!t) {
      work.append(el("p", "Add a track to place notes.", "sound-empty"));
      return;
    }
    const drum = t.voice >= 7 && t.voice < 13;
    const edit = box("sound-edit"),
      bar = box("sound-edit-heading", el("h2", t.name + " · " + p.name));
    if (t.voice >= 7) {
      bar.append(
        setBtn(
          action(drum ? "Drum grid" : "Piano roll", () => {
            ui.wave = false;
            a.render();
          }),
          !ui.wave,
        ),
        setBtn(
          action("Waveform", () => {
            ui.wave = true;
            a.render();
          }),
          ui.wave,
        ),
      );
    }
    if (!ui.wave || t.voice < 7) {
      for (const k of ["draw", "select"])
        bar.append(
          setBtn(
            action(
              k === "draw" ? "Draw" : "Select",
              () => {
                ui.tool = k;
                a.render();
              },
              "sound-tool-" + k,
            ),
            ui.tool === k,
          ),
        );
      bar.append(
        select(
          "Grid resolution",
          [
            [1, "Grid 1/16"],
            [2, "Grid 1/8"],
            [4, "Grid 1/4"],
          ],
          ui.grid,
          (v) => {
            ui.grid = +v;
            a.render();
          },
        ),
      );
      if (!drum)
        bar.append(
          select(
            "Pitch range",
            Array.from({ length: 10 }, (_, o) => [
              o,
              pitch(o * 12) + "–" + pitch(Math.min(127, o * 12 + 24)),
            ]),
            ui.octave,
            (x) => {
              ui.octave = +x;
              a.render();
            },
          ),
        );
    }
    edit.append(bar);
    if (ui.wave && t.voice >= 7) {
      const sample = a.lib.samples.find((x) => x.id === t.sample);
      edit.append(SoundEffects.waveEditor(a, sample, sample.edit, t.voice));
    } else
      edit.append(
        gridRuler(a),
        piano(a),
        box("velocity-strip", el("span", "Velocity"), velocity(a)),
      );
    work.append(edit);
    instrument(ins, t, a);
    const nf = noteFields(a);
    if (nf) ins.append(nf);
    const routes = details(
      "Track and song",
      field(
        "Track name",
        input("Track name", t.name, (n) => a.mutate(() => (t.name = n)), {
          type: "text",
        }),
      ),
      field(
        "Hardware voice",
        select(
          "Track voice",
          voices
            .map((n, v) => [v, n])
            .filter(
              ([v]) =>
                v === t.voice ||
                (!a.lib.reserved.includes(v) &&
                  !s.tracks.some((t) => t.voice === v) &&
                  (v < 7 || a.lib.samples.length)),
            ),
          t.voice,
          (id) =>
            a.mutate(() => {
              const old = t.voice;
              for (const p of s.patterns)
                for (const n of p.notes) if (n.voice === old) n.voice = +id;
              t.voice = +id;
              t.sample = t.voice >= 7 ? t.sample || a.lib.samples[0].id : null;
              if (t.voice >= 4 && t.voice < 7) t.instrument.pan = 3;
              ui.voice = t.voice;
            }),
        ),
      ),
      check("Play on game startup", a.lib.startup === s.command, (on) =>
        a.mutate(() => (a.lib.startup = on ? s.command : null)),
      ),
      action("Remove track", async () => {
        const ok = await dialog(
          "Remove " + t.name + "?",
          (b) => {
            b.append(el("p", "All notes on this track will be removed."));
            return () => true;
          },
          "Remove track",
        );
        if (ok)
          a.mutate(() => {
            s.tracks = s.tracks.filter((x) => x !== t);
            for (const p of s.patterns)
              p.notes = p.notes.filter((n) => n.voice !== t.voice);
            ui.note = -1;
          });
      }),
    );
    ins.append(
      routes,
      action("Play song in game", () => a.game(false), "sound-in-game"),
    );
  }
  return { draw, tools, instrument, range, pan };
})();
