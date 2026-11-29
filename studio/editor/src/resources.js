"use strict";
(() => {
  const {
    $,
    panels,
    project,
    call,
    file,
    edit,
    safe,
    element,
    button,
    status,
  } = Studio;
  const legacy = panels.sprites;
  const canvas = $("frame-canvas"),
    ctx = canvas.getContext("2d", { willReadFrequently: true });
  const preview = $("frame-preview"),
    previewCtx = preview.getContext("2d");
  const defaults = [
    "#181828",
    "#343548",
    "#50475a",
    "#756478",
    "#9a7d82",
    "#c15247",
    "#df624c",
    "#edba6b",
    "#f2c89b",
    "#ece1c0",
    "#394f56",
    "#4e7273",
    "#79948c",
    "#a7b5a9",
  ];
  let library = null,
    virtual = {},
    resource = null,
    animation = null,
    current = 0,
    images = [],
    serial = 0;
  let mode = "resources",
    formMode = "new",
    brush = "Pencil",
    ink = defaults[7],
    xPixel = 0,
    yPixel = 0;
  let playing = false,
    timer = 0,
    stroke = null,
    busy = false,
    pendingChange = null,
    filter = "",
    currentLoad = 0;
  const history = new Map();
  const slug = (s) =>
    s
      .trim()
      .toLowerCase()
      .split(/[ _-]+/)
      .filter(Boolean)
      .join("_");
  const framePath = (r, a, i) =>
    (r.kind === "background" ? "sprites/bg/" : "sprites/") +
    r.id +
    "/" +
    a.id +
    "/" +
    String(i + 1).padStart(3, "0") +
    ".png";
  const raw = async (path) => virtual[path] ?? (await file(path));
  const source = (data) => "data:image/png;base64," + data;
  const option = (text, fn, attrs = {}) => button(text, fn, attrs);
  function stop() {
    playing = false;
    cancelAnimationFrame(timer);
    timer = 0;
    $("animation-play").textContent = "Play";
    $("animation-play").setAttribute("aria-pressed", "false");
  }
  function adopt() {
    for (const [path, data] of Object.entries(virtual))
      if (!project.edits.has(path)) edit(path, data);
    virtual = {};
  }
  async function resourceOp(op, png) {
    const generation = project.generation;
    const result = await call("spriteOp", {
      op,
      changes: Object.fromEntries(project.edits),
      png,
    });
    if (project.generation !== generation)
      throw Error("The open project changed");
    if (op.type === "list") virtual = result.changes;
    else {
      for (const [path, value] of Object.entries(result.changes)) {
        await file(path);
        if (project.generation !== generation)
          throw Error("The open project changed");
        edit(path, value);
      }
      virtual = {};
    }
    library = result.library;
    return result;
  }
  function present() {
    $("graphics-workspace").hidden = mode !== "resources";
    $("legacy-graphics").hidden = mode !== "atlases";
  }
  function imageFrom(data) {
    const im = new Image();
    im.src = source(data);
    return im.decode().then(() => im);
  }
  function list() {
    const host = $("resource-list");
    host.replaceChildren();
    if (!library) return;
    const generation = serial;
    for (const [kind, label] of [
      ["background", "Backgrounds"],
      ["sprite", "Sprites"],
    ]) {
      const group = library.resources.filter(
        (r) =>
          r.kind === kind &&
          (r.name + " " + r.animations.map((a) => a.name).join(" "))
            .toLowerCase()
            .includes(filter),
      );
      host.append(element("h3", label + " (" + group.length + ")"));
      for (const r of group) {
        const b = option("", () => select(r.id), {
          class: "resource-entry",
          "data-resource": r.id,
          "aria-current": String(r.id === resource?.id),
        });
        const thumb = element("img");
        thumb.alt = "";
        const desc = element("span", r.name);
        desc.append(
          element(
            "small",
            (kind === "sprite" ? "Sprite" : "Background") +
              " · " +
              r.width +
              " × " +
              r.height,
          ),
        );
        b.append(thumb, desc);
        host.append(b);
        const path = framePath(r, r.animations[0], 0);
        thumb.dataset.framePath = path;
        void raw(path)
          .then((data) => {
            if (data && generation === serial && thumb.isConnected)
              thumb.src = source(data);
          })
          .catch(() => {});
        if (r === resource && r.kind === "sprite") {
          for (const a of r.animations)
            host.append(
              option(a.name + " · " + a.frames, () => select(r.id, a.id), {
                class: "resource-clip",
                "aria-current": String(a === animation),
              }),
            );
        }
      }
    }
  }
  function sizeCanvas() {
    if (!resource || mode !== "resources" || project.panel !== "sprites")
      return;
    const stage = $("frame-stage");
    const fit = Math.min(
      (stage.clientWidth - 24) / resource.width,
      (stage.clientHeight - 24) / resource.height,
    );
    let zoom =
      $("frame-zoom").value === "fit"
        ? fit >= 1
          ? Math.floor(fit)
          : Math.max(0.1, fit)
        : Number($("frame-zoom").value);
    const width = Math.round(resource.width * zoom) + "px";
    const height = Math.round(resource.height * zoom) + "px";
    if (canvas.style.width !== width) canvas.style.width = width;
    if (canvas.style.height !== height) canvas.style.height = height;
  }
  function showPreview() {
    previewCtx.clearRect(0, 0, preview.width, preview.height);
    previewCtx.drawImage(canvas, 0, 0);
    $("frame-pixel").textContent = "x " + xPixel + " · y " + yPixel;
  }
  function display(i) {
    if (!images[i]) return;
    current = i;
    canvas.dataset.framePath = images[i].path;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(images[i].image, 0, 0);
    showPreview();
    $("frame-slider").value = String(i + 1);
    $("frame-count").textContent = "Frame " + (i + 1) + " / " + images.length;
    for (const b of $("frame-strip").children)
      b.setAttribute("aria-current", String(Number(b.dataset.index) === i));
    const h = history.get(images[i].path);
    $("frame-undo").disabled = !h?.past.length;
    $("frame-redo").disabled = !h?.future.length;
  }
  function setInk(color) {
    ink = color;
    $("frame-ink").value = color;
    for (const b of $("frame-palette").children)
      b.setAttribute("aria-pressed", String(b.dataset.color === ink));
  }
  function chooseBrush(tool) {
    brush = tool;
    for (const b of $("frame-brushes").children)
      b.setAttribute("aria-pressed", String(tool === b.textContent));
  }
  const hex = (r, g, b) =>
    "#" + [r, g, b].map((n) => n.toString(16).padStart(2, "0")).join("");
  function palette() {
    const colors = new Set(),
      surface = document.createElement("canvas"),
      c = surface.getContext("2d", { willReadFrequently: true });
    surface.width = resource.width;
    surface.height = resource.height;
    for (const frame of images) {
      c.clearRect(0, 0, surface.width, surface.height);
      c.drawImage(frame.image, 0, 0);
      const v = c.getImageData(0, 0, surface.width, surface.height).data;
      for (let i = 0; i < v.length && colors.size < 32; i += 4)
        if (v[i + 3]) colors.add(hex(v[i], v[i + 1], v[i + 2]));
    }
    // Empty frames start with the project's familiar inks. All frames accept custom colors.
    if (!colors.size) defaults.forEach((c) => colors.add(c));
    const host = $("frame-palette");
    host.replaceChildren();
    for (const color of colors) {
      const b = option(
        "",
        () => {
          setInk(color);
          if (brush === "Eraser" || brush === "Eyedropper")
            chooseBrush("Pencil");
        },
        { title: color, "aria-label": "Use " + color, "data-color": color },
      );
      b.style.background = color;
      host.append(b);
    }
    setInk(colors.has(ink) ? ink : colors.values().next().value);
  }
  function tabs() {
    const host = $("animation-tabs");
    host.replaceChildren();
    if (resource.kind === "background") {
      host.append(element("span", "Background · Neo Geo", "subtle"));
      return;
    }
    for (const a of resource.animations) {
      const b = option(a.name, () => select(resource.id, a.id), {
        "aria-current": String(a === animation),
        "data-animation": a.id,
      });
      b.append(element("small", String(a.frames)));
      host.append(b);
    }
    host.append(
      option("+ Animation", () => drawer("animation"), { id: "add-animation" }),
    );
  }
  function rail() {
    const host = $("frame-strip");
    host.replaceChildren();
    for (const [i, f] of images.entries()) {
      const b = option(
        "",
        () => {
          finish();
          stop();
          display(i);
        },
        {
          "data-index": String(i),
          "aria-label": "Frame " + (i + 1),
          class: "frame-thumb",
        },
      );
      const img = element("img");
      img.alt = "";
      img.src = source(f.data);
      b.append(img, document.createTextNode(String(i + 1)));
      host.append(b);
    }
    $("frame-slider").max = String(images.length);
    $("animation-fps").value = animation.fps;
    $("animation-loop").checked = animation.loop;
    $("animation-play").disabled = images.length <= 1;
    $("frame-slider").disabled = images.length <= 1;
  }
  async function select(id, aid, index = 0) {
    if (!library) return;
    finish();
    stop();
    const request = ++serial;
    resource = library.resources.find((r) => r.id === id) || null;
    animation =
      resource?.animations.find((a) => a.id === aid) || resource?.animations[0];
    images = [];
    delete canvas.dataset.framePath;
    current = 0;
    list();
    for (const n of [
      "animation-tabs",
      "frame-tools",
      "frame-surface",
      "frame-timeline",
    ])
      $(n).hidden = !resource;
    $("resource-empty").hidden = Boolean(resource);
    $("resource-title").textContent = resource?.name || "Graphics library";
    $("resource-size").textContent = resource
      ? (resource.kind === "background" ? "Background" : "Sprite") +
        " · " +
        resource.width +
        " × " +
        resource.height
      : "";
    if (!resource) return;
    tabs();
    $("frame-timeline").hidden = resource.kind === "background";
    const r = resource,
      a = animation;
    const frames = await Promise.all(
      Array.from({ length: a.frames }, async (_, i) => {
        const path = framePath(r, a, i),
          data = await raw(path);
        if (!data) throw Error("Missing frame " + path);
        return { path, data, image: await imageFrom(data) };
      }),
    );
    if (request !== serial) return;
    images = frames;
    canvas.width = preview.width = r.width;
    canvas.height = preview.height = r.height;
    xPixel = Math.min(xPixel, r.width - 1);
    yPixel = Math.min(yPixel, r.height - 1);
    rail();
    palette();
    display(Math.min(index, images.length - 1));
    sizeCanvas();
  }
  function remember(path, previous) {
    const h = history.get(path) || { past: [], future: [] };
    h.past.push(previous);
    h.future = [];
    while (
      h.past.length > 32 ||
      (h.past.length > 1 &&
        h.past.reduce((n, v) => n + v.length, 0) > 8_000_000)
    )
      h.past.shift();
    history.set(path, h);
  }
  function updateFrame(data, image) {
    const f = images[current];
    f.data = data;
    f.image = image;
    adopt();
    edit(f.path, data);
    const thumb = $("frame-strip").children[current]?.querySelector("img");
    if (thumb) thumb.src = source(data);
    for (const im of $("resource-list").querySelectorAll("img"))
      if (im.dataset.framePath === f.path) im.src = source(data);
    display(current);
  }
  function snapshot() {
    const copy = document.createElement("canvas");
    copy.width = canvas.width;
    copy.height = canvas.height;
    copy.getContext("2d").drawImage(canvas, 0, 0);
    return copy;
  }
  function finish() {
    const active = stroke;
    stroke = null;
    if (!active?.changed || !images[current]) return;
    const data = canvas.toDataURL("image/png").split(",")[1];
    if (data === images[current].data) return;
    remember(images[current].path, images[current].data);
    updateFrame(data, snapshot());
  }
  async function restore(back) {
    finish();
    stop();
    const f = images[current],
      h = f && history.get(f.path);
    if (!h) return;
    const from = back ? h.past : h.future,
      to = back ? h.future : h.past;
    if (!from.length) return;
    const value = from.at(-1),
      im = await imageFrom(value);
    if (f !== images[current] || from.at(-1) !== value) return;
    to.push(f.data);
    from.pop();
    updateFrame(value, im);
  }
  function point(e) {
    const rect = canvas.getBoundingClientRect();
    return [
      Math.max(
        0,
        Math.min(
          canvas.width - 1,
          Math.floor(((e.clientX - rect.left) * canvas.width) / rect.width),
        ),
      ),
      Math.max(
        0,
        Math.min(
          canvas.height - 1,
          Math.floor(((e.clientY - rect.top) * canvas.height) / rect.height),
        ),
      ),
    ];
  }
  function dot(x, y) {
    if (brush === "Eraser") {
      ctx.clearRect(x, y, 1, 1);
    } else {
      ctx.fillStyle = ink;
      ctx.fillRect(x, y, 1, 1);
    }
  }
  function line(x, y) {
    let a = stroke.x,
      b = stroke.y;
    const dx = Math.abs(x - a),
      dy = -Math.abs(y - b),
      sx = a < x ? 1 : -1,
      sy = b < y ? 1 : -1;
    let err = dx + dy;
    for (;;) {
      dot(a, b);
      if (a === x && b === y) break;
      const e = 2 * err;
      if (e >= dy) {
        err += dy;
        a += sx;
      }
      if (e <= dx) {
        err += dx;
        b += sy;
      }
    }
    stroke.x = x;
    stroke.y = y;
    stroke.changed = true;
  }
  function fill(x, y) {
    const im = ctx.getImageData(0, 0, canvas.width, canvas.height);
    const v = new Uint32Array(im.data.buffer),
      start = y * canvas.width + x,
      old = v[start],
      bytes = new Uint8ClampedArray(
        [1, 3, 5].map((i) => parseInt(ink.slice(i, i + 2), 16)).concat(255),
      );
    const color = new Uint32Array(bytes.buffer)[0];
    if (old === color) return false;
    const stack = [start];
    v[start] = color;
    while (stack.length) {
      let i = stack.pop();
      const visit = (n) => {
        if (v[n] === old) {
          v[n] = color;
          stack.push(n);
        }
      };
      if (i % canvas.width) visit(i - 1);
      if (i % canvas.width < canvas.width - 1) visit(i + 1);
      if (i >= canvas.width) visit(i - canvas.width);
      if (i + canvas.width < v.length) visit(i + canvas.width);
    }
    ctx.putImageData(im, 0, 0);
    return true;
  }
  function begin(x, y) {
    if (!images[current] || busy) return;
    stop();
    xPixel = x;
    yPixel = y;
    stroke = { x, y, changed: false };
    if (brush === "Eyedropper") {
      const p = ctx.getImageData(x, y, 1, 1).data;
      if (p[3]) {
        setInk(hex(...p));
        chooseBrush("Pencil");
      }
      stroke = null;
    } else if (brush === "Fill") {
      stroke.changed = fill(x, y);
      finish();
    } else line(x, y);
    showPreview();
  }
  canvas.onpointerdown = (e) => {
    if (e.button !== 0) return;
    canvas.focus();
    canvas.setPointerCapture(e.pointerId);
    begin(...point(e));
  };
  canvas.onpointermove = (e) => {
    if (!stroke) return;
    [xPixel, yPixel] = point(e);
    line(xPixel, yPixel);
    showPreview();
  };
  canvas.onpointerup =
    canvas.onpointercancel =
    canvas.onlostpointercapture =
      finish;
  canvas.onkeydown = (e) => {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const dirs = {
      ArrowLeft: [-1, 0],
      ArrowRight: [1, 0],
      ArrowUp: [0, -1],
      ArrowDown: [0, 1],
    };
    if (dirs[e.key]) {
      e.preventDefault();
      xPixel = Math.max(0, Math.min(canvas.width - 1, xPixel + dirs[e.key][0]));
      yPixel = Math.max(
        0,
        Math.min(canvas.height - 1, yPixel + dirs[e.key][1]),
      );
      showPreview();
    } else if ([" ", "Enter", "Delete", "Backspace"].includes(e.key)) {
      e.preventDefault();
      const was = brush;
      if (["Delete", "Backspace"].includes(e.key)) brush = "Eraser";
      begin(xPixel, yPixel);
      finish();
      chooseBrush(was);
    }
  };
  function play() {
    finish();
    if (playing) {
      stop();
      return;
    }
    if (images.length < 2) return;
    playing = true;
    $("animation-play").textContent = "Pause";
    $("animation-play").setAttribute("aria-pressed", "true");
    let start = performance.now(),
      from = current;
    if (from === images.length - 1 && !animation.loop) {
      from = 0;
      display(0);
    }
    function tick(time) {
      if (!playing) return;
      const i = from + Math.floor(((time - start) * animation.fps) / 1000);
      if (!animation.loop && i >= images.length) {
        display(images.length - 1);
        stop();
        return;
      }
      if (current !== i % images.length) display(i % images.length);
      timer = requestAnimationFrame(tick);
    }
    timer = requestAnimationFrame(tick);
  }
  function drawer(kind) {
    finish();
    stop();
    formMode = kind;
    $("resource-form").reset();
    $("resource-error").textContent = "";
    $("resource-drawer").hidden = false;
    $("drawer-title").textContent =
      kind === "new" ? "New resource" : "New animation";
    formFields();
    $("resource-name").focus();
  }
  function formFields() {
    const fresh = formMode === "new",
      bg = $("resource-form").elements["graphics-type"].value === "background";
    $("resource-type").hidden = !fresh;
    $("sprite-dimensions").hidden = !fresh || bg;
    $("background-size").hidden = !fresh || !bg;
    $("animation-fields").hidden = fresh;
    for (const id of [
      "resource-width",
      "resource-height",
      "initial-animation",
      "initial-frames",
    ])
      $(id).disabled = !fresh || bg;
    for (const id of ["new-frame-count", "new-animation-fps"])
      $(id).disabled = fresh;
    $("resource-submit").textContent = fresh
      ? bg
        ? "Create background"
        : "Create sprite"
      : "Add animation";
  }
  function dismiss() {
    $("resource-drawer").hidden = true;
    $("resource-new").focus();
  }
  async function mutation(op, fn, png) {
    if (busy) return;
    finish();
    stop();
    busy = true;
    $("graphics-workspace").inert = true;
    Studio.dirtyChanged();
    pendingChange = resourceOp(op, png).then(fn);
    try {
      await pendingChange;
    } finally {
      busy = false;
      pendingChange = null;
      $("graphics-workspace").inert = false;
      Studio.dirtyChanged();
    }
  }
  $("resource-form").onsubmit = async (e) => {
    e.preventDefault();
    const name = $("resource-name").value.trim(),
      kind = e.currentTarget.elements["graphics-type"].value;
    try {
      if (formMode === "new")
        await mutation(
          {
            type: "create",
            name,
            kind,
            ...(kind === "sprite"
              ? {
                  width: Number($("resource-width").value),
                  height: Number($("resource-height").value),
                  animation: $("initial-animation").value.trim(),
                  frames: Number($("initial-frames").value),
                }
              : {}),
          },
          async () => {
            dismiss();
            await select(slug(name));
          },
        );
      else {
        const id = resource.id;
        await mutation(
          {
            type: "addAnimation",
            id,
            name,
            frames: Number($("new-frame-count").value),
            fps: Number($("new-animation-fps").value),
          },
          async () => {
            dismiss();
            await select(id, slug(name));
          },
        );
      }
    } catch (err) {
      $("resource-error").textContent = String(err.message || err);
    }
  };
  function timing() {
    if (!images.length || !animation || resource.kind !== "sprite") return;
    const fps = Number($("animation-fps").value);
    if (!Number.isInteger(fps) || fps < 1 || fps > 60) {
      $("animation-fps").value = animation.fps;
      return;
    }
    if (fps === animation.fps && animation.loop === $("animation-loop").checked)
      return;
    stop();
    adopt();
    animation.fps = fps;
    animation.loop = $("animation-loop").checked;
    edit(
      "sprites/index.json",
      Studio.encode(JSON.stringify(library, null, 2) + "\n"),
    );
  }
  $("animation-fps").oninput = () => Studio.dirtyChanged();
  $("resource-type").onchange = formFields;
  $("resource-new").onclick = () => drawer("new");
  $("drawer-close").onclick = $("drawer-cancel").onclick = dismiss;
  $("resource-drawer").onkeydown = (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      dismiss();
    }
  };
  $("resource-query").oninput = (e) => {
    filter = e.target.value.trim().toLowerCase();
    list();
  };
  $("frame-slider").oninput = (e) => {
    finish();
    stop();
    display(Number(e.target.value) - 1);
  };
  $("animation-play").onclick = play;
  $("animation-loop").onchange = $("animation-fps").onchange = timing;
  $("frame-undo").onclick = safe(() => restore(true));
  $("frame-redo").onclick = safe(() => restore(false));
  $("frame-ink").oninput = (e) => {
    setInk(e.target.value);
    chooseBrush("Pencil");
  };
  $("frame-zoom").onchange = sizeCanvas;
  for (const tool of ["Pencil", "Eraser", "Fill", "Eyedropper"])
    $("frame-brushes").append(option(tool, () => chooseBrush(tool)));
  chooseBrush(brush);
  $("frame-import").onchange = safe(async (e) => {
    const input = e.currentTarget,
      selected = input.files[0];
    input.value = "";
    const previous = images[current];
    if (!selected || !previous) return;
    if (selected.size > 10_000_000) throw Error("Choose a PNG up to 10 MB.");
    const r = resource.id,
      a = animation.id,
      i = current,
      generation = project.generation;
    const data = Studio.bytes64(new Uint8Array(await selected.arrayBuffer()));
    if (generation !== project.generation || previous !== images[current])
      throw Error("Select the frame again to import the PNG.");
    await mutation(
      { type: "import", id: r, animation: a, frame: i + 1 },
      async () => {
        remember(previous.path, previous.data);
        await select(r, a, i);
      },
      data,
    );
  });
  let resizeFrame = 0;
  const resize = new ResizeObserver(() => {
    if (resizeFrame) return;
    resizeFrame = requestAnimationFrame(() => {
      resizeFrame = 0;
      sizeCanvas();
    });
  });
  resize.observe($("frame-stage"));
  async function show() {
    present();
    if (mode === "atlases") return legacy.show();
    const request = ++currentLoad;
    await resourceOp({ type: "list" });
    if (request !== currentLoad || project.panel !== "sprites") return;
    const id =
      resource?.id ||
      library.resources.find((r) => r.id === "ronin")?.id ||
      library.resources.find((r) => r.kind === "sprite")?.id ||
      library.resources[0]?.id;
    await select(id, animation?.id, current);
  }
  $("open-atlases").onclick = safe(async () => {
    finish();
    stop();
    mode = "atlases";
    present();
    await legacy.show();
  });
  $("return-resources").onclick = safe(async () => {
    legacy.flush();
    mode = "resources";
    await show();
  });
  panels.sprites = {
    show,
    focus: () => (mode === "atlases" ? legacy.focus() : canvas.focus()),
    pending: () =>
      busy ||
      (mode === "resources" &&
        animation &&
        project.panel === "sprites" &&
        document.activeElement === $("animation-fps") &&
        $("animation-fps").value !== String(animation.fps)),
    flush: async () => {
      if (pendingChange) await pendingChange;
      if (mode === "atlases") legacy.flush();
      else {
        finish();
        timing();
      }
    },
    leave: () => {
      finish();
      stop();
      if (mode === "atlases") legacy.leave();
    },
    undo: () =>
      mode === "atlases" ? legacy.undo() : safe(() => restore(true))(),
    redo: () =>
      mode === "atlases" ? legacy.redo() : safe(() => restore(false))(),
    reset() {
      serial++;
      currentLoad++;
      stop();
      stroke = null;
      library = resource = animation = null;
      images = [];
      virtual = {};
      history.clear();
      mode = "resources";
      busy = false;
      filter = "";
      $("resource-query").value = "";
      $("resource-list").replaceChildren();
      $("animation-tabs").replaceChildren();
      $("frame-strip").replaceChildren();
      delete canvas.dataset.framePath;
      $("resource-drawer").hidden = true;
      $("graphics-workspace").inert = false;
      legacy.reset();
      present();
    },
  };
})();
