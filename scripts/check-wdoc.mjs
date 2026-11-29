// Run with Bun so the official validator can be imported directly from TypeScript.
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [repository, ...documents] = process.argv.slice(2);
if (!repository || documents.length === 0) {
  throw Error(
    "Usage: bun scripts/check-wdoc.mjs /path/to/wdoc/monorepo game.wdoc [...]",
  );
}

const validator = resolve(
  repository,
  "validator.wdoc.info/src/app/validation/validate-document.ts",
);
const { validateDocument } = await import(pathToFileURL(validator).href);
for (const file of documents) {
  const { format, verdict, checks } = await validateDocument(
    await Bun.file(file).arrayBuffer(),
  );
  console.log(
    JSON.stringify({
      file,
      format,
      verdict,
      checks: checks.filter((check) => check.level === "error"),
    }),
  );
  if (format !== "valid" || verdict !== "valid") process.exitCode = 1;
}
