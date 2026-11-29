"use strict";
(() => {
  const {
    $,
    project,
    panels,
    paths,
    file,
    edit,
    decode,
    encode,
    element,
    safe,
    dialogChoice,
  } = Studio;
  const lib = window.PixelLibraries,
    states = new Map();
  let view = null,
    current = "",
    loadId = 0;
  let scoreText = null;
  function menu() {
    const select = $("source-list");
    const options = paths().filter((path) =>
      /\.(c|h|s|md|json|txt)$/i.test(path),
    );
    select.replaceChildren(
      ...options.map((path) => {
        const opt = element("option", path);
        opt.value = path;
        return opt;
      }),
    );
    if (current) select.value = current;
    return options;
  }
  function position(state) {
    const pos = state.selection.main.head,
      line = state.doc.lineAt(pos);
    $("code-position").textContent =
      "Line " +
      line.number +
      ", column " +
      (pos - line.from + 1) +
      " · " +
      state.doc.lines +
      " lines";
  }
  async function open(path) {
    if (!path) return;
    const id = ++loadId;
    let state = view && path === current ? view.state : states.get(path);
    const data = await file(path);
    if (id !== loadId) return;
    if (path === "assets/audio.json" && data !== scoreText) {
      state = null;
      scoreText = data;
    }
    if (!state) {
      state = lib.codeState(
        data === null ? "" : decode(data),
        path,
        (update) => {
          if (update.docChanged) {
            const content = encode(update.state.sliceDoc());
            if (path === "assets/audio.json") scoreText = content;
            edit(path, content);
          }
          if (update.docChanged || update.selectionSet) position(update.state);
        },
      );
    }
    if (view && current) states.set(current, view.state);
    current = path;
    if (view) view.setState(state);
    else view = new lib.EditorView({ state, parent: $("code-input") });
    $("source-list").value = path;
    position(state);
    view.requestMeasure();
  }
  async function locate(path, line, col) {
    if (current !== path) await open(path);
    const target = view.state.doc.line(
      Math.max(1, Math.min(line, view.state.doc.lines)),
    );
    const pos = Math.min(target.to, target.from + Math.max(0, col - 1));
    view.dispatch({
      selection: { anchor: pos },
      effects: lib.EditorView.scrollIntoView(pos, { y: "center" }),
    });
    view.focus();
  }
  const find = () => {
    if (view) {
      lib.openSearchPanel(view);
    }
  };
  async function add() {
    const input = $("new-path");
    input.value = "";
    const dialog = $("file-dialog");
    const hint = $("file-hint");
    hint.textContent = "Use src/ for C files or include/ for headers.";
    const form = dialog.querySelector("form");
    form.querySelector("button[value=cancel]").onclick = () =>
      dialog.close("cancel");
    form.onsubmit = (e) => {
      if (e.submitter?.value !== "add") return;
      const name = input.value.trim();
      const valid =
        /^(src\/(?:[^/]+\/)*[^/]+\.c|(?:include|src)\/(?:[^/]+\/)*[^/]+\.h)$/.test(
          name,
        );
      if (
        !valid ||
        name
          .split("/")
          .some((p) => p.startsWith(".") || /[\\:\x00-\x1f]/.test(p)) ||
        paths().some(
          (p) =>
            p.normalize("NFD").toLowerCase() ===
            name.normalize("NFD").toLowerCase(),
        )
      ) {
        e.preventDefault();
        hint.textContent = "Choose a new .c or .h path in the project.";
        input.focus();
      }
    };
    const choice = dialogChoice(dialog);
    input.focus();
    if ((await choice) !== "add") return;
    const path = input.value.trim();
    await file(path);
    edit(
      path,
      encode(
        path.endsWith(".h") ? "#pragma once\n" : '#include "pixelronin.h"\n',
      ),
    );
    menu();
    await open(path);
    view.focus();
  }
  $("source-list").addEventListener(
    "change",
    safe(() => open($("source-list").value)),
  );
  $("add-file").addEventListener("click", safe(add));
  $("code-find").onclick = find;
  panels.code = {
    async show() {
      const files = menu();
      if (!view)
        await open(files.includes("src/main.c") ? "src/main.c" : files[0]);
      else if (current === "assets/audio.json") await open(current);
      else view.requestMeasure();
    },
    locate,
    add,
    focus: () => view?.focus(),
    find,
    undo: () => view && lib.undo(view),
    redo: () => view && lib.redo(view),
    reset() {
      loadId++;
      view?.destroy();
      view = null;
      current = "";
      scoreText = null;
      states.clear();
    },
  };
})();
