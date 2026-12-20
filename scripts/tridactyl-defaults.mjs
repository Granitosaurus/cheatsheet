#!/usr/bin/env node
// Regenerates src/sources/tridactyl_defaults.json: tridactyl's default
// normal-mode binds, read from the TypeScript sources embedded in the
// extension's source map.
//
//   node scripts/tridactyl-defaults.mjs path/to/tridactyl.xpi > src/sources/tridactyl_defaults.json
//
// The xpi of an installed tridactyl is in
// ~/.mozilla/firefox/<profile>/extensions/.
import { execFileSync } from "node:child_process";

const xpi = process.argv[2];
if (!xpi) {
  console.error("usage: tridactyl-defaults.mjs <tridactyl.xpi>");
  process.exit(2);
}
const map = JSON.parse(
  execFileSync("unzip", ["-p", xpi, "content.js.map"], { maxBuffer: 1 << 30 }),
);
const at = map.sources.findIndex((s) => s.endsWith("src/lib/config.ts"));
if (at < 0) throw new Error("config.ts not found in the source map");
const ts = map.sourcesContent[at];
const head = "nmaps: Record<string, string> = {";
const start = ts.indexOf(head) + head.length - 1;
const end = ts.indexOf("\n    }\n", start) + 6;
const nmaps = new Function(`return (${ts.slice(start, end)})`)();
const binds = Object.entries(nmaps)
  // the Konami-code easter egg
  .filter(([trigger]) => !trigger.startsWith("<AS-ArrowUp><AS-ArrowUp>"))
  .map(([trigger, action]) => ({ trigger, action }));
console.log(JSON.stringify(binds, null, 1));
