"use strict";
const SoundView = (() => {
  const { element: el, button, safe } = Studio;
  const voices = [
    "FM1",
    "FM2",
    "FM3",
    "FM4",
    "SSG1",
    "SSG2",
    "SSG3",
    "A1",
    "A2",
    "A3",
    "A4",
    "A5",
    "A6",
    "B1",
  ];
  const colors = [
    "#f3907e",
    "#edc06a",
    "#69c9b7",
    "#68bdb2",
    "#93ade4",
    "#adb3e5",
    "#bac3ed",
    "#be98d9",
    "#c3a1dc",
    "#c9a9d1",
    "#f39780",
    "#edc06a",
    "#69c9b7",
    "#88b8d4",
  ];
  const pitch = (n) =>
    ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"][n % 12] +
    (Math.floor(n / 12) - 1);
  function box(cls, ...children) {
    const node = el("div", undefined, cls);
    node.append(...children.filter((x) => x !== null && x !== undefined));
    return node;
  }
  function action(label, fn, id, cls) {
    return button(label, fn, {
      ...(id ? { id } : {}),
      ...(cls ? { class: cls } : {}),
    });
  }
  function select(label, items, value, fn, id) {
    const node = el("select");
    node.setAttribute("aria-label", label);
    if (id) node.id = id;
    for (const item of items) {
      const [val, name] = Array.isArray(item) ? item : [item, item];
      const o = el("option", name);
      o.value = val;
      node.append(o);
    }
    node.value = value;
    node.onchange = safe(() => fn(node.value));
    return node;
  }
  function validName(value) {
    const name = value.trim();
    if (
      !name ||
      new TextEncoder().encode(name).length > 64 ||
      /[\u0000-\u001f\u007f]/.test(name)
    )
      throw Error("Choose a name of 1–64 UTF-8 bytes.");
    return name;
  }
  function input(
    label,
    value,
    fn,
    { type = "number", min, max, step = 1, id } = {},
  ) {
    const node = el("input");
    node.type = type;
    node.setAttribute("aria-label", label);
    node.defaultValue = node.value = value ?? "";
    if (id) node.id = id;
    if (type !== "text") {
      if (min !== undefined) node.min = min;
      if (max !== undefined) node.max = max;
      node.step = step;
    }
    node.onchange = safe(() => {
      if (!node.reportValidity() || !node.value.trim()) {
        node.value = value ?? "";
        return;
      }
      return fn(type === "text" ? validName(node.value) : Number(node.value));
    });
    return node;
  }
  function field(label, node) {
    const l = el("label", undefined, "sound-field");
    l.append(el("span", label), node);
    return l;
  }
  function check(label, yes, fn, id) {
    const n = el("input");
    n.type = "checkbox";
    n.checked = yes;
    if (id) n.id = id;
    n.onchange = safe(() => fn(n.checked));
    const l = el("label", undefined, "sound-check");
    l.append(n, document.createTextNode(label));
    return l;
  }
  function heading(text, ...right) {
    return box("sound-heading", el("h2", text), ...right);
  }
  function details(label, ...children) {
    const d = el("details");
    d.append(el("summary", label), ...children);
    return d;
  }
  function upload(label, accept, fn, id) {
    const l = el("label", label, "button sound-upload");
    const n = el("input");
    n.type = "file";
    n.accept = accept;
    n.id = id;
    n.setAttribute("aria-label", label);
    n.onchange = safe(async () => {
      const f = n.files[0];
      if (!f) return;
      try {
        if (f.size > 10000000) throw Error("Choose a file smaller than 10 MB.");
        await fn(f);
      } finally {
        n.value = "";
      }
    });
    l.append(n);
    return l;
  }
  async function dialog(title, make, confirm = "Save") {
    const d = el("dialog", undefined, "sound-dialog"),
      form = el("form");
    form.method = "dialog";
    const body = box("sound-form");
    const submit = el("button", confirm, "primary");
    submit.type = "submit";
    submit.value = "ok";
    const cancel = el("button", "Cancel");
    cancel.type = "button";
    cancel.onclick = () => d.close("cancel");
    const err = el("p", undefined, "sound-form-error");
    err.setAttribute("role", "alert");
    const read = make(body);
    form.append(
      el("h2", title),
      body,
      err,
      box("dialog-actions", cancel, submit),
    );
    d.append(form);
    document.body.append(d);
    return new Promise((resolve) => {
      let value;
      form.onsubmit = async (e) => {
        e.preventDefault();
        try {
          submit.disabled = true;
          for (const text of body.querySelectorAll("input[type=text]"))
            text.value = validName(text.value);
          value = await read();
          d.close("ok");
        } catch (e) {
          err.textContent = e.message || String(e);
        } finally {
          submit.disabled = false;
        }
      };
      d.addEventListener(
        "close",
        () => {
          d.remove();
          resolve(d.returnValue === "ok" ? value : null);
        },
        { once: true },
      );
      d.showModal();
      (body.querySelector("input,select") || submit).focus();
    });
  }
  function canvas(label, cls, draw, onPointer) {
    const c = el("canvas", undefined, cls);
    c.setAttribute("aria-label", label);
    if (onPointer) {
      c.tabIndex = 0;
      c.style.touchAction = "none";
    }
    let lastW = 0,
      lastH = 0;
    const paint = () => {
      if (!c.isConnected) return;
      const w = c.clientWidth,
        h = c.clientHeight;
      if (!w || !h) return;
      const d = Math.min(2, window.devicePixelRatio || 1);
      if (w !== lastW || h !== lastH) {
        c.width = Math.round(w * d);
        c.height = Math.round(h * d);
        lastW = w;
        lastH = h;
      }
      const ctx = c.getContext("2d");
      ctx.setTransform(d, 0, 0, d, 0, 0);
      ctx.clearRect(0, 0, w, h);
      draw(ctx, w, h);
    };
    c.repaint = paint;
    requestAnimationFrame(paint);
    if (onPointer) {
      const pos = (e) => {
        const r = c.getBoundingClientRect();
        return {
          x: Math.max(0, Math.min(0.999999, (e.clientX - r.left) / r.width)),
          y: Math.max(0, Math.min(0.999999, (e.clientY - r.top) / r.height)),
          px: e.clientX - r.left,
          w: r.width,
          h: r.height,
        };
      };
      c.onpointerdown = safe((e) => {
        if (e.button !== 0) return;
        c.focus();
        c.setPointerCapture(e.pointerId);
        onPointer("down", pos(e), e, c);
      });
      c.onpointermove = (e) => {
        if (c.hasPointerCapture(e.pointerId)) onPointer("move", pos(e), e, c);
      };
      c.onpointerup = safe((e) => {
        if (c.hasPointerCapture(e.pointerId)) {
          c.releasePointerCapture(e.pointerId);
          onPointer("up", pos(e), e, c);
        }
      });
      c.onpointercancel = (e) => onPointer("cancel", pos(e), e, c);
    }
    return c;
  }
  function line(ctx, x, y, xx, yy, color, width = 1) {
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    ctx.beginPath();
    ctx.moveTo(x, y);
    ctx.lineTo(xx, yy);
    ctx.stroke();
  }
  function waveform(
    ctx,
    w,
    h,
    pcm,
    start = 0,
    end = 1,
    color = colors[0],
    scale = () => 1,
  ) {
    if (!pcm?.length) return;
    ctx.fillStyle = color;
    const mid = h / 2;
    const count = pcm.length;
    for (let x = 0; x < w; x++) {
      const i = Math.floor((start + (x / w) * (end - start)) * count),
        j = Math.min(
          count,
          Math.max(
            i + 1,
            Math.floor((start + ((x + 1) / w) * (end - start)) * count),
          ),
        );
      let lo = 0,
        hi = 0;
      const stride = Math.max(1, Math.floor((j - i) / 64));
      for (let k = i; k < j; k += stride) {
        lo = Math.min(lo, pcm[k]);
        hi = Math.max(hi, pcm[k]);
      }
      const gain = scale((start + (x / w) * (end - start)) * count);
      ctx.fillRect(
        x,
        mid - hi * mid * gain,
        1,
        Math.max(1, (hi - lo) * mid * gain),
      );
    }
  }
  function treatment(wave, cut) {
    const start = Math.round((cut.start_ms * wave.rate) / 1000),
      end = Math.min(
        wave.pcm.length,
        Math.round(((cut.end_ms ?? wave.ms) * wave.rate) / 1000),
      );
    const fadeIn = (cut.fade_in_ms * wave.rate) / 1000,
      fadeOut = (cut.fade_out_ms * wave.rate) / 1000;
    let gain = 1;
    if (cut.normalize) {
      let peak = 0;
      for (let i = start; i < end; i++)
        peak = Math.max(peak, Math.abs(wave.pcm[i]));
      if (peak) gain = 0.98 / peak;
    }
    return (pos) =>
      gain *
      (fadeIn ? Math.max(0, Math.min(1, (pos - start) / fadeIn)) : 1) *
      (fadeOut ? Math.max(0, Math.min(1, (end - pos - 1) / fadeOut)) : 1);
  }
  function wav(bytes) {
    const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const str = (o) => String.fromCharCode(...bytes.subarray(o, o + 4));
    if (bytes.length < 12 || str(0) !== "RIFF" || str(8) !== "WAVE")
      throw Error("Choose a PCM WAV file.");
    const limit = v.getUint32(4, true) + 8;
    if (limit > bytes.length) throw Error("Truncated WAV container.");
    let fmt, data, size;
    for (let i = 12; i + 8 <= limit; ) {
      const n = v.getUint32(i + 4, true),
        from = i + 8;
      if (from + n > limit) throw Error("Truncated WAV chunk.");
      if (str(i) === "fmt " && n >= 16) fmt = from;
      if (str(i) === "data") {
        data = from;
        size = n;
      }
      i = from + n + (n % 2);
    }
    if (!fmt || !data) throw Error("WAV format or samples are missing.");
    const type = v.getUint16(fmt, true),
      ch = v.getUint16(fmt + 2, true),
      rate = v.getUint32(fmt + 4, true),
      bits = v.getUint16(fmt + 14, true),
      width = bits / 8;
    if (
      !(
        (type === 1 && [8, 16, 24, 32].includes(bits)) ||
        (type === 3 && bits === 32)
      ) ||
      ![1, 2].includes(ch) ||
      rate < 4000 ||
      rate > 192000 ||
      !size ||
      size % (ch * width) !== 0 ||
      v.getUint16(fmt + 12, true) !== ch * width
    )
      throw Error("Choose a mono or stereo PCM WAV (8–32 bits, 4–192 kHz).");
    const pcm = new Float32Array(size / (width * ch));
    for (let i = 0; i < pcm.length; i++) {
      let sum = 0;
      for (let c = 0; c < ch; c++) {
        const o = data + (i * ch + c) * width;
        let n =
          type === 3
            ? v.getFloat32(o, true)
            : bits === 8
              ? (bytes[o] - 128) / 128
              : bits === 16
                ? v.getInt16(o, true) / 32768
                : bits === 24
                  ? ((bytes[o] << 8) |
                      (bytes[o + 1] << 16) |
                      (bytes[o + 2] << 24)) /
                    2147483648
                  : v.getInt32(o, true) / 2147483648;
        if (!Number.isFinite(n))
          throw Error("The WAV contains a non-finite sample.");
        sum += Math.max(-1, Math.min(1, n));
      }
      pcm[i] = sum / ch;
    }
    return { pcm, rate, ms: Math.ceil((pcm.length * 1000) / rate) };
  }
  return {
    el,
    box,
    action,
    select,
    input,
    field,
    check,
    heading,
    details,
    upload,
    dialog,
    canvas,
    line,
    waveform,
    treatment,
    wav,
    voices,
    colors,
    pitch,
  };
})();
