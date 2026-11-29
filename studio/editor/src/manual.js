"use strict";
(() => {
  const { $, panels, call, element, button, safe } = Studio;
  let pages = [],
    current = "",
    results = [],
    timer = 0,
    searchId = 0,
    pageId = 0;
  const query = $("manual-query"),
    viewer = $("manual-page"),
    list = $("manual-results");
  function markSelection() {
    for (const b of list.querySelectorAll("button")) {
      if (b.dataset.id === current) b.setAttribute("aria-current", "page");
      else b.removeAttribute("aria-current");
    }
  }
  async function read(id, line, fragment) {
    const request = ++pageId,
      page = await call("page", { id });
    if (request !== pageId) return;
    current = page.id;
    viewer.innerHTML = window.PixelLibraries.markdown(page.markdown);
    for (const h of viewer.querySelectorAll("h1,h2,h3,h4")) {
      h.id = h.textContent
        .toLowerCase()
        .trim()
        .replace(/[^\p{L}\p{N}\s-]/gu, "")
        .replace(/\s+/g, "-");
    }
    markSelection();
    viewer.scrollTop = 0;
    let target = fragment ? document.getElementById(fragment) : null;
    if (line && !target) {
      const blocks = [...viewer.querySelectorAll("[data-line]")].filter(
        (el) => Number(el.dataset.line) <= line,
      );
      target = blocks.at(-1);
    }
    if (target && viewer.contains(target)) {
      target.classList.add("match");
      target.scrollIntoView({ block: "center" });
    }
  }
  async function search() {
    const seq = ++searchId,
      text = query.value.trim();
    const rows = text ? await call("search", { query: text }) : pages;
    if (seq !== searchId || text !== query.value.trim()) return;
    results = rows;
    list.inert = false;
    list.setAttribute("aria-busy", "false");
    list.replaceChildren();
    $("manual-count").textContent =
      rows.length +
      (text ? (rows.length === 1 ? " result" : " results") : " guides");
    if (!rows.length) {
      list.append(element("p", "No matching guides.", "hint"));
      return;
    }
    for (const item of rows) {
      const b = button("", () => read(item.id, item.line), {
        class: "manual-result",
        "data-id": item.id,
      });
      b.append(element("span", item.title));
      if (text) b.append(element("small", item.excerpt));
      list.append(b);
    }
    markSelection();
  }
  query.addEventListener("input", () => {
    list.inert = true;
    list.setAttribute("aria-busy", "true");
    clearTimeout(timer);
    timer = setTimeout(safe(search), 100);
  });
  query.addEventListener(
    "keydown",
    safe(async (e) => {
      if (e.key === "Enter") {
        clearTimeout(timer);
        await search();
        if (results.length) await read(results[0].id, results[0].line);
      }
      if (e.key === "ArrowDown") list.querySelector("button")?.focus();
    }),
  );
  viewer.addEventListener(
    "click",
    safe(async (e) => {
      const a = e.target.closest("a[href]");
      if (!a) return;
      const href = a.getAttribute("href");
      if (/^https?:\/\//i.test(href)) return;
      e.preventDefault();
      const [part, anchor] = href.split("#");
      const name = part.split("/").pop().replace(/\.md$/, "");
      if (!part || pages.some((p) => p.id === name))
        await read(name || current, 0, anchor && decodeURIComponent(anchor));
      else Studio.status("Project reference · " + href);
    }),
  );
  panels.manual = {
    async show() {
      if (!pages.length) pages = await call("manual");
      await search();
      if (!current)
        await read(
          pages.some((p) => p.id === "studio") ? "studio" : "quickstart",
        );
    },
    focus() {
      query.focus();
      query.select();
    },
    find() {
      this.focus();
    },
  };
})();
