"use strict";
const Studio = (() => {
  const $ = (id) => document.getElementById(id);
  const project = {
    info: null,
    generation: 0,
    panel: "welcome",
    originals: new Map(),
    edits: new Map(),
  };
  const panels = {};
  let busy = false,
    frame = null,
    previewSha = "",
    previousPanel = "code";
  let auditionCommands = [];
  let controllerPoll = 0,
    lastButtons = -1;
  function stopController() {
    cancelAnimationFrame(controllerPoll);
    controllerPoll = 0;
    lastButtons = -1;
  }
  function pollController() {
    if (!frame) {
      stopController();
      return;
    }
    const buttons = document.hasFocus() ? pixelroninGamepadMask() : 0;
    if (buttons !== lastButtons)
      frame.contentWindow.postMessage(
        { pixelronin: "controller", buttons },
        "*",
      );
    lastButtons = buttons;
    controllerPoll = requestAnimationFrame(pollController);
  }
  const call = (method, args = {}) =>
    window.webkit.messageHandlers.studio.postMessage({ method, ...args });
  function bytes64(bytes) {
    let raw = "";
    for (let i = 0; i < bytes.length; i += 8192)
      raw += String.fromCharCode(...bytes.subarray(i, i + 8192));
    return btoa(raw);
  }
  const encode = (text) => bytes64(new TextEncoder().encode(text));
  const decode = (encoded) =>
    new TextDecoder("utf-8", { fatal: true }).decode(
      Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0)),
    );
  function element(tag, text, cls) {
    const node = document.createElement(tag);
    if (text !== undefined) node.textContent = text;
    if (cls) node.className = cls;
    return node;
  }
  function button(text, action, attrs = {}) {
    const node = element("button", text);
    for (const [key, value] of Object.entries(attrs))
      node.setAttribute(key, value);
    node.addEventListener("click", safe(action));
    return node;
  }
  function status(message, level) {
    $("status").textContent = message;
    $("status-light").className = level || (hasEdits() ? "dirty" : "");
  }
  function safe(fn) {
    return (...args) => {
      try {
        return Promise.resolve(fn(...args)).catch((error) => showError(error));
      } catch (error) {
        showError(error);
      }
    };
  }
  function showError(error, title) {
    const message = error?.message || String(error);
    status(message.split("\n")[0], "error");
    $("error-title").textContent =
      title || "Studio could not complete the action";
    $("error-detail").textContent = message;
    $("error-copy").hidden = !(
      project.info &&
      /conflict|changed on disk|changed during|cannot verify the project/i.test(
        message,
      )
    );
    if (!$("error-dialog").open) {
      $("error-dialog").returnValue = "ok";
      $("error-dialog").showModal();
    }
  }
  function hasEdits() {
    return (
      project.edits.size > 0 ||
      Boolean(panels.audio?.pendingNumber() || panels.sprites?.pending?.())
    );
  }
  function dirtyChanged() {
    updateTitle();
    status(hasEdits() ? "Unsaved changes" : "All changes saved");
  }
  function updateTitle() {
    const name = project.info?.config.title || "Projects";
    const dirty = hasEdits();
    $("project-name").textContent = name;
    $("save").textContent = dirty ? "Save •" : "Save";
    $("revision").textContent = project.info
      ? "WDoc · " + project.info.revision.slice(0, 10)
      : "";
    document
      .querySelectorAll("[data-project]")
      .forEach((b) => (b.disabled = !project.info || busy));
    document
      .querySelectorAll("[data-panel]")
      .forEach(
        (b) => (b.disabled = b.dataset.panel !== "manual" && !project.info),
      );
    void call("edited", {
      dirty,
      title: project.info ? name : "Projects",
    }).catch(() => {});
  }
  async function file(path) {
    if (project.edits.has(path)) return project.edits.get(path);
    if (!project.originals.has(path)) {
      const generation = project.generation;
      const source = project.info.files.some((item) => item.path === path)
        ? (await call("read", { path })).content
        : null;
      if (generation !== project.generation)
        throw Error("The open project changed.");
      project.originals.set(path, source);
    }
    return project.edits.has(path)
      ? project.edits.get(path)
      : project.originals.get(path);
  }
  function edit(path, data) {
    if (!project.info) return;
    const wasDirty = hasEdits();
    if ((project.originals.get(path) ?? null) === data)
      project.edits.delete(path);
    else project.edits.set(path, data);
    if (wasDirty !== hasEdits()) dirtyChanged();
  }
  function paths() {
    const names = new Set(project.info.files.map((item) => item.path));
    for (const [path, value] of project.edits)
      if (value === null) names.delete(path);
      else names.add(path);
    return [...names].sort();
  }
  async function flush() {
    for (const panel of Object.values(panels)) await panel.flush?.();
  }
  async function save() {
    await flush();
    const changes = Object.fromEntries(project.edits);
    const info = await call("save", { version: project.info.version, changes });
    for (const [name, value] of Object.entries(changes)) {
      // A user can keep typing, including undoing back to the old disk content, during a save.
      const working = project.edits.has(name)
        ? project.edits.get(name)
        : (project.originals.get(name) ?? null);
      project.originals.set(name, value);
      if (working === value) project.edits.delete(name);
      else project.edits.set(name, working);
    }
    project.info = info;
    for (const [path, data] of Object.entries(
      info.synchronized_graphics || {},
    )) {
      project.originals.set(path, data);
    }
    updateTitle();
    status(
      hasEdits() ? "Saved project · newer edits pending" : "Project saved",
    );
  }
  function dialogChoice(dialog) {
    return new Promise((resolve) => {
      dialog.returnValue = "cancel";
      dialog.addEventListener("close", () => resolve(dialog.returnValue), {
        once: true,
      });
      dialog.showModal();
    });
  }
  async function canLeave() {
    await flush();
    if (!hasEdits()) return true;
    const choice = await dialogChoice($("confirm-dialog"));
    if (choice === "save") {
      await save();
      return true;
    }
    return choice === "discard";
  }
  function clearPreview() {
    stopController();
    if (frame) frame.remove();
    frame = null;
    previewSha = "";
    auditionCommands = [];
    $("preview-empty").hidden = false;
    $("game-controls").hidden = true;
    $("cartridge-info").textContent = "";
    $("build-output").replaceChildren(
      element("p", "Ready to compile.", "subtle"),
    );
  }
  function loadPreview(result, built, sound = []) {
    auditionCommands = sound;
    stopController();
    const nextFrame = element("iframe");
    nextFrame.id = "game-frame";
    nextFrame.title = "Playable Neo Geo cartridge";
    nextFrame.sandbox = "allow-scripts";
    nextFrame.allow = "autoplay; fullscreen";
    nextFrame.setAttribute("allowfullscreen", "");
    nextFrame.srcdoc = result.html;
    if (frame) frame.remove();
    frame = nextFrame;
    previewSha = result.sha256;
    $("preview-empty").hidden = true;
    $("cartridge").insertBefore(frame, $("game-controls"));
    $("game-controls").hidden = false;
    for (const control of $("game-controls").querySelectorAll("button"))
      control.disabled = true;
    $("cartridge-info").textContent =
      (built ? "Cartridge" : "Previous build") +
      " · " +
      previewSha.slice(0, 12);
    if (built) {
      const out = $("build-output");
      out.replaceChildren(
        element(
          "p",
          result.cache_hit ? "Build succeeded · cached" : "Build succeeded",
          "success",
        ),
      );
      out.append(
        element("p", "Revision " + result.revision),
        element("p", "ROM " + previewSha.slice(0, 16)),
      );
    }
  }
  function buildFailure(error) {
    const message = error?.message || String(error);
    const out = $("build-output");
    out.replaceChildren(element("p", "Build failed", "failure"));
    const files = paths();
    for (const line of message.split("\n")) {
      const match = line.match(/((?:src|include)\/[^:\n]+):(\d+)(?::(\d+))?/);
      if (match && files.includes(match[1]))
        out.append(
          button(
            line,
            async () => {
              await showPanel("code");
              await panels.code.locate(
                match[1],
                Number(match[2]),
                Number(match[3] || 1),
              );
            },
            { class: "diagnostic" },
          ),
        );
      else out.append(element("pre", line));
    }
    status(
      frame
        ? "Build failed · previous cartridge available"
        : "Build failed · see Build output",
      "error",
    );
  }
  async function play(sound = []) {
    panels.audio?.stop?.();
    await save();
    status("Compiling cartridge…");
    $("build-output").replaceChildren(element("p", "Building…"));
    let result;
    try {
      result = await call("build", { version: project.info.version });
    } catch (e) {
      buildFailure(e);
      return;
    }
    loadPreview(result, true, sound);
    if (["manual", "sprites", "audio"].includes(project.panel))
      await showPanel("game");
    status(
      hasEdits()
        ? "Playing saved revision · newer edits pending"
        : "Cartridge built · starting player",
    );
  }
  async function showPanel(name) {
    if (name !== "manual" && name !== "welcome" && !project.info)
      name = "welcome";
    const prior = project.panel;
    if (prior !== name) panels[prior]?.leave?.();
    project.panel = name;
    if (name === "manual" || name === "audio")
      frame?.contentWindow.postMessage({ pixelronin: "pause" }, "*");
    if (!["game", "welcome", "manual"].includes(name)) previousPanel = name;
    $("welcome").hidden = name !== "welcome";
    $("workbench").hidden = name === "welcome";
    $("workbench").dataset.view = name;
    for (const key of ["code", "sprites", "audio", "manual"])
      $("panel-" + key).hidden = name !== key;
    document.querySelectorAll("[data-panel]").forEach((b) => {
      if (b.dataset.panel === name) b.setAttribute("aria-current", "page");
      else b.removeAttribute("aria-current");
    });
    $("expand-game").setAttribute(
      "aria-label",
      name === "game" ? "Return to editor" : "Expand game preview",
    );
    $("expand-game").title = $("expand-game").getAttribute("aria-label");
    if (name === "game")
      frame?.contentWindow.postMessage({ pixelronin: "focus" }, "*");
    if (panels[name]) await panels[name].show();
  }
  async function replaceProject(info) {
    if (!info) return;
    $("editor-column").inert = false;
    project.generation++;
    for (const panel of Object.values(panels)) panel.reset?.();
    project.info = info;
    project.edits.clear();
    project.originals.clear();
    clearPreview();
    updateTitle();
    await showPanel("code");
    if (info.config_error) {
      await panels.code.locate("pixelronin.json", 1, 1);
      status(info.config_error, "error");
    } else status("Opened " + info.config.title);
    const last = await call("lastBuild");
    if (last) loadPreview(last, false);
  }
  async function command(name, args = {}) {
    if (document.querySelector("dialog[open]")) return;
    $("project-actions").hidden = true;
    $("project-menu").setAttribute("aria-expanded", "false");
    if (["code", "sprites", "audio", "game", "newSource"].includes(name)) {
      if (!project.info || $("editor-column").inert) return;
      if (name === "newSource") {
        await showPanel("code");
        await panels.code.add();
      } else {
        await showPanel(name);
        panels[name]?.focus?.();
      }
      return;
    }
    if (name === "docs") {
      await showPanel("manual");
      panels.manual.focus();
      return;
    }
    if (name === "preview")
      return showPanel(project.panel === "game" ? previousPanel : "game");
    if (["undo", "redo", "find"].includes(name)) {
      if ($("editor-column").inert) return;
      if (name !== "find" && document.activeElement?.matches("input,textarea"))
        document.execCommand(name);
      else panels[project.panel]?.[name]?.();
      return;
    }
    if (busy) return;
    if (!["open", "new", "recent"].includes(name) && !project.info) return;
    busy = true;
    updateTitle();
    try {
      if (["open", "new", "recent", "reload"].includes(name)) {
        $("editor-column").inert = true;
        if (!(await canLeave())) return;
        const method = {
          open: "chooseOpen",
          new: "chooseNew",
          recent: "openRecent",
          reload: "reload",
        }[name];
        const result = await call(method, args);
        if (result) await replaceProject(result);
      } else if (name === "copy") {
        await flush();
        $("editor-column").inert = true;
        const result = await call("chooseCopy", {
          changes: Object.fromEntries(project.edits),
        });
        if (result) await replaceProject(result);
      } else if (name === "save") {
        await save();
        return !hasEdits();
      } else if (name === "play") await play(args.sound);
    } finally {
      busy = false;
      $("editor-column").inert = false;
      updateTitle();
    }
  }
  window.pixelroninCommand = safe(command);
  window.addEventListener("message", (event) => {
    if (!frame || event.source !== frame.contentWindow || !event.data) return;
    if (event.data.pixelronin === "ready") {
      if (auditionCommands.length) {
        frame.contentWindow.postMessage(
          { pixelronin: "audition", commands: auditionCommands },
          "*",
        );
        auditionCommands = [];
      }
      for (const control of $("game-controls").querySelectorAll("button"))
        control.disabled = false;
    }
    if (event.data.pixelronin === "transport") {
      const playing = event.data.playing === true,
        muted = event.data.muted === true;
      if (playing && !controllerPoll) pollController();
      else if (!playing) stopController();
      $("game-play").textContent = playing ? "Pause" : "Play";
      $("game-play").setAttribute(
        "aria-label",
        playing ? "Pause game" : "Play game",
      );
      $("game-sound").textContent = muted ? "Sound off" : "Sound on";
      $("game-sound").setAttribute("aria-pressed", String(muted));
      $("cartridge-info").textContent =
        event.data.status + " · " + previewSha.slice(0, 12);
      if (
        $("status").textContent === "Cartridge built · starting player" &&
        event.data.status === "Playing"
      )
        status("Playing · click the game for keyboard input");
    }
  });
  async function init() {
    $("game-controls").addEventListener("click", (event) => {
      const action =
        event.target.closest("[data-transport]")?.dataset.transport;
      if (action && frame)
        frame.contentWindow.postMessage({ pixelronin: action }, "*");
    });
    document.addEventListener("click", (e) => {
      const button = e.target.closest("[data-command],[data-panel]");
      if (button?.dataset.command)
        void window.pixelroninCommand(button.dataset.command);
      if (button?.dataset.panel) void safe(showPanel)(button.dataset.panel);
      if (!e.target.closest(".project-switch")) {
        $("project-actions").hidden = true;
        $("project-menu").setAttribute("aria-expanded", "false");
      }
    });
    $("project-menu").onclick = () => {
      $("project-actions").hidden = !$("project-actions").hidden;
      $("project-menu").setAttribute(
        "aria-expanded",
        String(!$("project-actions").hidden),
      );
      if (!$("project-actions").hidden)
        $("project-actions").querySelector("button").focus();
    };
    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && !$("project-actions").hidden) {
        $("project-actions").hidden = true;
        $("project-menu").setAttribute("aria-expanded", "false");
        $("project-menu").focus();
      }
      if (!(e.metaKey || e.ctrlKey) || document.querySelector("dialog[open]"))
        return;
      const name =
        { Digit1: "code", Digit2: "sprites", Digit3: "audio", Digit4: "game" }[
          e.code
        ] ||
        {
          s: e.shiftKey ? "copy" : "save",
          k: "docs",
          Enter: "play",
          o: "open",
          n: e.altKey ? "newSource" : "new",
        }[e.key.length === 1 ? e.key.toLowerCase() : e.key];
      if (name) {
        e.preventDefault();
        void window.pixelroninCommand(name);
      }
    });
    $("expand-game").onclick = () => window.pixelroninCommand("preview");
    $("error-dialog").addEventListener("close", () => {
      if ($("error-dialog").returnValue === "copy")
        void window.pixelroninCommand("copy");
    });
    updateTitle();
    try {
      const initial = await call("boot");
      if (initial) {
        await replaceProject(initial);
        return;
      }
    } catch (error) {
      showError(error, "Could not open the project");
    }
    const recent = await call("recent");
    for (const path of recent) {
      const b = button("", () => command("recent", { path }));
      b.append(element("span", path.split("/").at(-1)), element("small", path));
      $("recent").append(b);
    }
    $("recent-section").hidden = !recent.length;
    await showPanel("welcome");
    status("Ready");
  }
  window.addEventListener("DOMContentLoaded", safe(init), { once: true });
  return {
    $,
    project,
    panels,
    call,
    bytes64,
    encode,
    decode,
    element,
    button,
    safe,
    status,
    showError,
    file,
    edit,
    dirtyChanged,
    paths,
    showPanel,
    dialogChoice,
    auditionGame: (commands) => command("play", { sound: commands }),
    command,
  };
})();
