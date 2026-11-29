import { harness } from "./unit-harness.mjs";
const [, , output, group] = process.argv;
const groups = ["editor", "graphics", "music", "player"];
if (!output || (group && !groups.includes(group)))
  throw Error(
    "Usage: node tests/browser/unit.mjs OUTPUT [editor|graphics|music|player]",
  );
const suite = await harness(output);
try {
  for (const name of group ? [group] : groups) {
    const { tests } = await import("./unit-" + name + ".mjs");
    await tests(suite);
  }
} finally {
  await suite.close();
}
