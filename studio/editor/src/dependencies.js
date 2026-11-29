// Build once for distribution. Studio loads the checked-in browser bundle offline.
import { basicSetup } from "codemirror";
import { EditorState } from "@codemirror/state";
import { EditorView, keymap, lineNumbers } from "@codemirror/view";
import { cpp } from "@codemirror/lang-cpp";
import {
  indentUnit,
  syntaxHighlighting,
  HighlightStyle,
} from "@codemirror/language";
import { undo, redo, indentWithTab } from "@codemirror/commands";
import { openSearchPanel } from "@codemirror/search";
import { tags } from "@lezer/highlight";
import MarkdownIt from "markdown-it";

const colors = HighlightStyle.define([
  { tag: [tags.keyword, tags.modifier], color: "#ed907c" },
  { tag: [tags.number, tags.bool], color: "#d5b7ea" },
  { tag: [tags.string, tags.character], color: "#d8c484" },
  { tag: [tags.comment], color: "#889c93", fontStyle: "italic" },
  { tag: [tags.typeName, tags.className], color: "#8bc8cb" },
  {
    tag: [tags.function(tags.variableName), tags.function(tags.propertyName)],
    color: "#8fc3ee",
  },
  { tag: [tags.meta, tags.processingInstruction], color: "#caa9d5" },
]);
const dark = EditorView.theme(
  {
    "&": { height: "100%", color: "#e4e6e7", backgroundColor: "#181a1f" },
    ".cm-scroller": {
      overflow: "auto",
      fontFamily: "var(--mono)",
      lineHeight: "1.65",
      fontSize: "13px",
    },
    ".cm-content": { padding: "18px 0", caretColor: "#ffd991" },
    ".cm-line": { padding: "0 14px 0 9px" },
    ".cm-gutters": {
      borderRight: "1px solid #31333b",
      backgroundColor: "#181a1f",
      color: "#898a93",
    },
    ".cm-lineNumbers .cm-gutterElement": { minWidth: "34px", padding: "0 8px" },
    ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "#ffffff09" },
    "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection":
      { backgroundColor: "#485368" },
    ".cm-cursor": { borderLeftColor: "#ffd991" },
    ".cm-panels": { background: "#262932", color: "#f0ede7" },
    ".cm-textfield": { background: "#17191f", color: "inherit" },
    ".cm-tooltip": {
      background: "#282c32",
      color: "inherit",
      border: "1px solid #484a50",
    },
  },
  { dark: true },
);
function codeState(text, path, notify) {
  return EditorState.create({
    doc: text,
    extensions: [
      basicSetup,
      lineNumbers(),
      dark,
      syntaxHighlighting(colors),
      indentUnit.of("    "),
      keymap.of([indentWithTab]),
      ...(text.includes("\r\n") ? [EditorState.lineSeparator.of("\r\n")] : []),
      ...(/\.[ch]$/i.test(path) ? [cpp()] : []),
      EditorView.contentAttributes.of({
        "aria-label": "Source code",
        spellcheck: "false",
        autocapitalize: "off",
      }),
      EditorView.updateListener.of(notify),
    ],
  });
}
const md = new MarkdownIt({ html: false, linkify: false, typographer: false });
// Keep fenced examples addressable by the Markdown line numbers returned by the CLI.
function codeBlock(tokens, index) {
  const token = tokens[index],
    first = token.map[0] + (token.type === "fence" ? 2 : 1);
  const lines = token.content.replace(/\n$/, "").split("\n");
  const content = lines
    .map(
      (line, i) =>
        '<span data-line="' +
        (first + i) +
        '">' +
        md.utils.escapeHtml(line) +
        "</span>",
    )
    .join("\n");
  return "<pre><code>" + content + "\n</code></pre>\n";
}
md.renderer.rules.fence = codeBlock;
md.renderer.rules.code_block = codeBlock;
function markdown(source) {
  const env = {};
  const tokens = md.parse(source, env);
  for (const t of tokens)
    if (t.map && t.nesting === 1) t.attrSet("data-line", String(t.map[0] + 1));
  return md.renderer.render(tokens, md.options, env);
}
window.PixelLibraries = {
  EditorView,
  EditorState,
  codeState,
  undo,
  redo,
  openSearchPanel,
  markdown,
};
