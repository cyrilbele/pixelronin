"use strict";
(() => {
  const { $, project, panels, file, edit, element, button, safe, status } =
    Studio;
  const store = new Map(),
    host = $("sprite-body");
  let s = null,
    layer = "sprites",
    ticket = 0,
    tool = "Draw",
    showGrid = true,
    stroke = null,
    copying = null;
  const names = { sprites: "Sprite atlas", fix: "FIX atlas" };
  function hex(r, g, b) {
    return "#" + [r, g, b].map((v) => v.toString(16).padStart(2, "0")).join("");
  }
  function colorKey(r, g, b) {
    return ((r >> 3) << 10) | ((g >> 3) << 5) | (b >> 3);
  }
  function rgb(color) {
    return [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16));
  }
  function geometry(data, size) {
    if (data === null)
      throw Error("The configured PNG is missing from this project.");
    if (data.length > 13_333_336 || data.length < 32)
      throw Error("Choose a PNG up to 10 MB.");
    const prefix = Uint8Array.from(atob(data.slice(0, 32)), (c) =>
      c.charCodeAt(0),
    );
    const dv = new DataView(prefix.buffer),
      w = dv.getUint32(16),
      h = dv.getUint32(20);
    if (
      dv.getUint32(0) !== 0x89504e47 ||
      dv.getUint32(4) !== 0x0d0a1a0a ||
      !w ||
      !h ||
      w % size ||
      h % size ||
      w * h > 2097152 ||
      (w * h) / size / size > 65535
    )
      throw Error(
        "Choose a single PNG atlas in multiples of " +
          size +
          " pixels, up to 2,097,152 pixels.",
      );
    return [w, h];
  }
  async function pixels(data, size) {
    const [w, h] = geometry(data, size);
    const raw = atob(data);
    for (let at = 8; at + 12 <= raw.length; ) {
      const n =
        raw.charCodeAt(at) * 16777216 +
        (raw.charCodeAt(at + 1) << 16) +
        (raw.charCodeAt(at + 2) << 8) +
        raw.charCodeAt(at + 3);
      if (raw.slice(at + 4, at + 8) === "acTL")
        throw Error("Arrange animation frames as tiles in a single PNG.");
      at += n + 12;
    }
    const img = new Image();
    img.src = "data:image/png;base64," + data;
    await img.decode();
    const canvas = element("canvas");
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    ctx.drawImage(img, 0, 0);
    return { canvas, ctx };
  }
  function palette(ctx, strict, checkAlpha = true) {
    const bits = ctx.getImageData(
        0,
        0,
        ctx.canvas.width,
        ctx.canvas.height,
      ).data,
      colors = new Map();
    for (let i = 0; i < bits.length; i += 4) {
      if (!bits[i + 3]) continue;
      if (checkAlpha && bits[i + 3] !== 255)
        throw Error(
          "Pixel alpha must be 0 or 255. Check pixel " +
            ((i / 4) % ctx.canvas.width) +
            ", " +
            Math.floor(i / 4 / ctx.canvas.width) +
            ".",
        );
      const key = colorKey(...bits.subarray(i, i + 3));
      if (!colors.has(key)) colors.set(key, hex(...bits.subarray(i, i + 3)));
      if (strict && colors.size > 15)
        throw Error(
          "The atlas exceeds its 15-color hardware palette. Choose an existing swatch.",
        );
    }
    return colors;
  }
  async function inspectImage(data, size) {
    try {
      const image = await pixels(data, size);
      return { ...image, colors: palette(image.ctx, false), error: null };
    } catch (error) {
      return {
        canvas: null,
        ctx: null,
        colors: new Map(),
        error: error.message || "The PNG could not be decoded.",
      };
    }
  }
  const count = () => (s.canvas.width * s.canvas.height) / (s.size * s.size);
  const origin = () => [
    (s.index % (s.canvas.width / s.size)) * s.size,
    Math.floor(s.index / (s.canvas.width / s.size)) * s.size,
  ];
  function historyPush(stack, value) {
    stack.push(value);
    let total = 0;
    for (let i = stack.length - 1; i >= 0; i--) {
      total += stack[i]?.length || 0;
      if (i < stack.length - 1 && (total > 16000000 || stack.length - i > 48)) {
        stack.splice(0, i + 1);
        break;
      }
    }
  }
  function commit() {
    const data = s.canvas.toDataURL("image/png").split(",")[1];
    if (data === s.data) return;
    historyPush(s.past, s.data);
    s.future.length = 0;
    s.data = data;
    edit(s.path, data);
    s.colors = palette(s.ctx, false, false);
  }
  function finish() {
    if (!stroke) return;
    const changed = stroke.changed;
    stroke = null;
    if (changed) {
      commit();
      drawPalette();
      drawCanvas();
    }
    buttons();
  }
  async function restore(back) {
    if (!s || s.loading) return;
    finish();
    const state = s,
      id = ticket,
      from = back ? s.past : s.future,
      to = back ? s.future : s.past;
    if (!from.length) return;
    s.loading = true;
    try {
      const data = from.at(-1),
        next = await inspectImage(data, state.size);
      if (state !== s || id !== ticket) return;
      historyPush(to, state.data);
      from.pop();
      Object.assign(state, next, { data });
      state.index = state.canvas ? Math.min(state.index, count() - 1) : 0;
      edit(state.path, data);
      render();
    } finally {
      state.loading = false;
    }
  }
  function buttons() {
    if (!$("sprite-undo") || !s) return;
    $("sprite-undo").disabled = !s.past.length;
    $("sprite-redo").disabled = !s.future.length;
    if (!s.canvas) return;
    $("tile-paste").disabled = copying?.width !== s.size;
    $("previous-tile").disabled = s.index === 0;
    $("next-tile").disabled = s.index >= count() - 1;
  }
  function drawPalette() {
    const list = $("palette");
    list.replaceChildren();
    for (const c of [...s.colors.values()].slice(0, 48)) {
      const b = button(
        "",
        () => {
          s.brush = c;
          s.selectedColor = null;
          tool = "Draw";
          refreshTools();
          drawPalette();
        },
        {
          title: c,
          "aria-label": "Paint " + c,
          "aria-pressed": String(c === s.brush),
        },
      );
      b.style.background = c;
      list.append(b);
    }
    $("ink").value = s.brush;
    $("palette-count").textContent = s.colors.size + " / 15 hardware colors";
  }
  function refreshTools() {
    for (const b of host.querySelectorAll("[data-tool]"))
      b.setAttribute("aria-pressed", String(b.dataset.tool === tool));
  }
  function drawCanvas() {
    const [x, y] = origin(),
      tile = $("tile-canvas"),
      ctx = tile.getContext("2d");
    ctx.clearRect(0, 0, s.size, s.size);
    ctx.drawImage(s.canvas, x, y, s.size, s.size, 0, 0, s.size, s.size);
    const atlas = $("atlas-canvas");
    if (atlas.width !== s.canvas.width || atlas.height !== s.canvas.height) {
      atlas.width = s.canvas.width;
      atlas.height = s.canvas.height;
    }
    const overview = atlas.getContext("2d");
    overview.clearRect(0, 0, atlas.width, atlas.height);
    overview.drawImage(s.canvas, 0, 0);
    const zoom = s.canvas.width <= 256 ? 2 : 1;
    atlas.style.width = atlas.width * zoom + "px";
    atlas.style.height = atlas.height * zoom + "px";
    Object.assign($("tile-marker").style, {
      left: x * zoom + "px",
      top: y * zoom + "px",
      width: s.size * zoom + "px",
      height: s.size * zoom + "px",
    });
    $("tile-index").value = s.index;
    $("tile-index").max = count() - 1;
    $("tile-dimensions").textContent =
      s.size + " × " + s.size + " pixels · " + count() + " tiles";
    positionCursor();
    buttons();
  }
  function positionCursor() {
    const stage = $("pixel-stage");
    stage.style.setProperty("--cursor-x", (100 * s.cursorX) / s.size + "%");
    stage.style.setProperty("--cursor-y", (100 * s.cursorY) / s.size + "%");
    $("tile-canvas").setAttribute(
      "aria-label",
      "Paint tile " +
        s.index +
        ", column " +
        (s.cursorX + 1) +
        ", row " +
        (s.cursorY + 1),
    );
  }
  function keyPaint(event) {
    if (s.loading || event.metaKey || event.ctrlKey || event.altKey) return;
    const move = {
      ArrowLeft: [-1, 0],
      ArrowRight: [1, 0],
      ArrowUp: [0, -1],
      ArrowDown: [0, 1],
    }[event.key];
    if (!move && ![" ", "Enter", "Backspace", "Delete"].includes(event.key))
      return;
    event.preventDefault();
    finish();
    $("pixel-stage").classList.add("keyboard-cursor");
    if (move) {
      s.cursorX = Math.max(0, Math.min(s.size - 1, s.cursorX + move[0]));
      s.cursorY = Math.max(0, Math.min(s.size - 1, s.cursorY + move[1]));
      positionCursor();
      return;
    }
    const brush = tool;
    const erase = ["Backspace", "Delete"].includes(event.key);
    if (erase) tool = "Erase";
    stroke = { changed: false, last: null, tool };
    paint(s.cursorX, s.cursorY);
    if (erase) tool = brush;
    finish();
  }
  function selectTile(n) {
    finish();
    if (!Number.isFinite(n)) n = 0;
    s.index = Math.max(0, Math.min(Math.trunc(n), count() - 1));
    drawCanvas();
  }
  function coordinate(e) {
    const rect = $("tile-canvas").getBoundingClientRect();
    return [
      Math.floor(((e.clientX - rect.left) * s.size) / rect.width),
      Math.floor(((e.clientY - rect.top) * s.size) / rect.height),
    ].map((v) => Math.max(0, Math.min(v, s.size - 1)));
  }
  function sample(tile, x, y) {
    const i = (y * s.size + x) * 4;
    return [...tile.data.slice(i, i + 4)];
  }
  function same(a, b) {
    return (
      a[3] === b[3] && (!a[3] || a.slice(0, 3).every((v, i) => v === b[i]))
    );
  }
  function applyPixel(tile, x, y, color) {
    if (same(sample(tile, x, y), color)) return false;
    tile.data.set(color, (y * s.size + x) * 4);
    return true;
  }
  function paint(x, y) {
    const [ox, oy] = origin(),
      tile = s.ctx.getImageData(ox, oy, s.size, s.size);
    const src = sample(tile, x, y),
      dest = tool === "Erase" ? [0, 0, 0, 0] : [...rgb(s.brush), 255];
    if (tool === "Pick") {
      if (src[3]) {
        s.brush = hex(...src.slice(0, 3));
        tool = "Draw";
      } else tool = "Erase";
      refreshTools();
      drawPalette();
      return;
    }
    if (
      dest[3] &&
      project.info.config.strict_palette &&
      s.colors.size >= 15 &&
      !s.colors.has(colorKey(...dest))
    ) {
      status(
        "Palette full · choose an existing swatch or use Replace swatch",
        "error",
      );
      return;
    }
    let changed = false;
    if (tool === "Fill") {
      if (same(src, dest)) return;
      const queue = [[x, y]];
      while (queue.length) {
        const [a, b] = queue.pop();
        if (
          a < 0 ||
          b < 0 ||
          a >= s.size ||
          b >= s.size ||
          !same(sample(tile, a, b), src)
        )
          continue;
        applyPixel(tile, a, b, dest);
        changed = true;
        queue.push([a - 1, b], [a + 1, b], [a, b - 1], [a, b + 1]);
      }
    } else {
      let [a, b] = stroke.last || [x, y];
      const dx = Math.abs(x - a),
        sx = a < x ? 1 : -1,
        dy = -Math.abs(y - b),
        sy = b < y ? 1 : -1;
      let err = dx + dy;
      while (true) {
        changed = applyPixel(tile, a, b, dest) || changed;
        if (a === x && b === y) break;
        const next = 2 * err;
        if (next >= dy) {
          err += dy;
          a += sx;
        }
        if (next <= dx) {
          err += dx;
          b += sy;
        }
      }
    }
    stroke.last = [x, y];
    if (changed) {
      s.ctx.putImageData(tile, ox, oy);
      stroke.changed = true;
      drawCanvas();
    }
  }
  function transform(kind) {
    finish();
    const [x, y] = origin(),
      tile = s.ctx.getImageData(x, y, s.size, s.size);
    if (kind === "copy") {
      copying = tile;
      buttons();
      status("Tile copied");
      return;
    }
    const next = s.ctx.createImageData(s.size, s.size);
    if (kind === "paste") {
      if (copying?.width !== s.size) return;
      next.data.set(copying.data);
    } else {
      for (let j = 0; j < s.size; j++)
        for (let i = 0; i < s.size; i++) {
          const a = kind === "h" ? s.size - 1 - i : i,
            b = kind === "v" ? s.size - 1 - j : j;
          next.data.set(sample(tile, a, b), (j * s.size + i) * 4);
        }
    }
    if (tile.data.every((v, i) => v === next.data[i])) return;
    s.ctx.putImageData(next, x, y);
    try {
      palette(s.ctx, project.info.config.strict_palette);
    } catch (e) {
      s.ctx.putImageData(tile, x, y);
      throw e;
    }
    commit();
    drawCanvas();
    drawPalette();
  }
  function replaceColor() {
    const from = s.selectedColor || s.brush,
      to = $("ink").value,
      old = rgb(from),
      dest = rgb(to);
    if (from === to)
      return status("Select a swatch, choose its new color, then replace it.");
    const tile = s.ctx.getImageData(0, 0, s.canvas.width, s.canvas.height);
    let changed = false;
    for (let i = 0; i < tile.data.length; i += 4)
      if (
        tile.data[i + 3] &&
        colorKey(...tile.data.subarray(i, i + 3)) === colorKey(...old)
      ) {
        tile.data.set(dest, i);
        changed = true;
      }
    if (changed) {
      s.ctx.putImageData(tile, 0, 0);
      s.brush = to;
      s.selectedColor = null;
      commit();
      drawPalette();
      drawCanvas();
    }
  }
  function render() {
    host.innerHTML =
      '<div class="toolbar"><label for="atlas-select">Atlas</label><select id="atlas-select"><option value="sprites">Sprite atlas</option><option value="fix">FIX atlas</option></select><span class="spacer"></span><button id="sprite-undo">Undo</button><button id="sprite-redo">Redo</button></div>';
    $("atlas-select").value = layer;
    $("atlas-select").onchange = safe(() => open($("atlas-select").value));
    $("sprite-undo").onclick = safe(() => restore(true));
    $("sprite-redo").onclick = safe(() => restore(false));
    if (s.error) {
      host.append(
        element("h2", names[layer] + " could not be opened", "section-title"),
        element("p", s.path, "subtle"),
        element("p", s.error),
        element("p", "Use Import PNG to replace this atlas.", "hint"),
      );
      buttons();
      return;
    }
    host.insertAdjacentHTML(
      "beforeend",
      '<div class="toolbar section-title"><label for="tile-index">Tile</label><button id="previous-tile" aria-label="Previous tile">‹</button><input id="tile-index" type="number" min="0"><button id="next-tile" aria-label="Next tile">›</button><span id="tile-dimensions" class="subtle"></span></div><div id="paint-tools" class="segmented"></div><div class="tile-work"><div id="pixel-stage" class="pixel-stage checker"><canvas id="tile-canvas" tabindex="0" aria-label="Paint selected tile"></canvas></div><div class="tool-column"><h3>Palette</h3><div id="palette" class="palette"></div><small id="palette-count" class="subtle"></small><div class="toolbar"><label for="ink">Ink</label><input id="ink" type="color"><button id="replace-color">Replace swatch</button></div><label><input type="checkbox" id="tile-grid"> Pixel grid</label></div></div><div id="tile-actions" class="toolbar section-title"></div><h2 class="section-title">Atlas overview</h2><p id="atlas-path" class="subtle"></p><div class="atlas-scroll"><div class="atlas-wrap checker"><canvas id="atlas-canvas" aria-label="Select a tile from the atlas"></canvas><span class="tile-marker" id="tile-marker"></span></div></div>',
    );
    $("tile-index").onchange = () => selectTile(Number($("tile-index").value));
    $("previous-tile").onclick = () => selectTile(s.index - 1);
    $("next-tile").onclick = () => selectTile(s.index + 1);
    for (const t of ["Draw", "Erase", "Fill", "Pick"])
      $("paint-tools").append(
        button(
          t,
          () => {
            tool = t;
            refreshTools();
          },
          { "data-tool": t },
        ),
      );
    refreshTools();
    const tile = $("tile-canvas");
    tile.width = tile.height = s.size;
    tile.setAttribute(
      "aria-description",
      "Arrow keys move one pixel. Space applies the selected tool. Delete erases.",
    );
    tile.onkeydown = keyPaint;
    tile.onpointerdown = (e) => {
      if (e.button !== 0 || s.loading) return;
      e.preventDefault();
      tile.focus();
      tile.setPointerCapture(e.pointerId);
      stroke = { id: e.pointerId, changed: false, last: null, tool };
      $("pixel-stage").classList.remove("keyboard-cursor");
      [s.cursorX, s.cursorY] = coordinate(e);
      paint(s.cursorX, s.cursorY);
      positionCursor();
    };
    tile.onpointermove = (e) => {
      if (
        stroke?.id === e.pointerId &&
        ["Draw", "Erase"].includes(stroke.tool)
      ) {
        [s.cursorX, s.cursorY] = coordinate(e);
        paint(s.cursorX, s.cursorY);
      }
    };
    tile.onpointerup =
      tile.onpointercancel =
      tile.onlostpointercapture =
        finish;
    $("tile-grid").checked = showGrid;
    const stage = $("pixel-stage");
    stage.classList.toggle("grid", showGrid);
    stage.style.setProperty("--cell", 100 / s.size + "%");
    $("tile-grid").onchange = () => {
      showGrid = $("tile-grid").checked;
      stage.classList.toggle("grid", showGrid);
    };
    $("ink").oninput = () => {
      if (!s.selectedColor) s.selectedColor = s.brush;
      s.brush = $("ink").value;
      tool = "Draw";
      refreshTools();
    };
    $("replace-color").onclick = safe(replaceColor);
    for (const [label, id] of [
      ["Flip H", "h"],
      ["Flip V", "v"],
      ["Copy tile", "copy"],
      ["Paste tile", "paste"],
    ])
      $("tile-actions").append(
        button(label, () => transform(id), { id: "tile-" + id }),
      );
    $("atlas-path").textContent =
      s.path + " · " + s.canvas.width + " × " + s.canvas.height;
    $("atlas-canvas").onclick = (e) => {
      const r = e.target.getBoundingClientRect();
      selectTile(
        Math.floor(
          (((e.clientY - r.top) / r.height) * s.canvas.height) / s.size,
        ) *
          (s.canvas.width / s.size) +
          Math.floor(
            (((e.clientX - r.left) / r.width) * s.canvas.width) / s.size,
          ),
      );
    };
    drawPalette();
    drawCanvas();
  }
  async function open(nextLayer) {
    finish();
    const id = ++ticket,
      path = project.info.config[nextLayer],
      size = nextLayer === "sprites" ? 16 : 8;
    layer = nextLayer;
    s = null;
    host.inert = true;
    $("import-png").disabled = true;
    try {
      const data = await file(path);
      if (id !== ticket) return;
      let state = store.get(path);
      if (!state || state.size !== size || state.data !== data) {
        const image = await inspectImage(data, size);
        if (id !== ticket) return;
        // Both project layers can reference one PNG. Their tile geometry differs,
        // but edits and undo history belong to the underlying file.
        if (!state || state.data !== data)
          state = { path, past: [], future: [] };
        Object.assign(state, image, {
          size,
          data,
          index: 0,
          cursorX: 0,
          cursorY: 0,
          loading: false,
          brush: state.brush || [...image.colors.values()][0] || "#f0c080",
        });
        store.set(path, state);
      }
      s = state;
      render();
    } finally {
      if (id === ticket) {
        host.inert = false;
        $("import-png").disabled = !s;
      }
    }
  }
  $("import-png").addEventListener(
    "change",
    safe(async (e) => {
      const selected = e.target.files[0];
      e.target.value = "";
      if (!selected || !s) return;
      if (selected.size > 10000000) throw Error("Choose a PNG up to 10 MB.");
      const state = s,
        id = ticket,
        data = Studio.bytes64(new Uint8Array(await selected.arrayBuffer())),
        next = await pixels(data, state.size);
      const colors = palette(next.ctx, project.info.config.strict_palette);
      if (id !== ticket || state !== s) return;
      finish();
      historyPush(s.past, s.data);
      s.future.length = 0;
      Object.assign(s, next, { colors, data, index: 0, error: null });
      s.brush = [...colors.values()][0] || "#f0c080";
      edit(s.path, data);
      render();
      status(names[layer] + " imported · save to keep the PNG");
    }),
  );
  panels.sprites = {
    show: () => open(layer),
    focus: () => ($("tile-canvas") || $("atlas-select"))?.focus(),
    flush: finish,
    leave: finish,
    undo: () => safe(() => restore(true))(),
    redo: () => safe(() => restore(false))(),
    reset() {
      ticket++;
      stroke = null;
      s = null;
      store.clear();
      layer = "sprites";
      copying = null;
      host.inert = false;
      $("import-png").disabled = true;
      host.replaceChildren();
    },
  };
})();
