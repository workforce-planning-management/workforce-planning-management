// What a page downloads, held to a budget (WPM-R328). Runs at the end of `pnpm run build`, so CI fails when a page grows past it.
//
// It reads the client build's own manifest and adds up the script files a page needs before it can show, compressed as the
// server sends them. It does not count styles, fonts, pictures, or files a page fetches later on purpose. Raise a budget only
// in a change that says what the extra download is for.

import { readFileSync } from "node:fs";
import { gzipSync } from "node:zlib";

const CLIENT = ".svelte-kit/output/client/";
const KB = 1000;
/** Compressed bytes: the frame every page has, the largest whole page, and one language's text. */
const BUDGET = { frame: 150 * KB, page: 260 * KB, language: 70 * KB };

const manifest = JSON.parse(
  readFileSync(`${CLIENT}.vite/manifest.json`, "utf8"),
);
const sizes = new Map();
function size(key) {
  if (!sizes.has(key))
    sizes.set(key, gzipSync(readFileSync(CLIENT + manifest[key].file)).length);
  return sizes.get(key);
}
/** Every file that `roots` import, themselves included. */
function needed(roots, seen = new Set()) {
  for (const key of roots) {
    if (seen.has(key)) continue;
    seen.add(key);
    needed(manifest[key].imports ?? [], seen);
  }
  return seen;
}
const total = (keys) => [...keys].reduce((sum, key) => sum + size(key), 0);

const keys = Object.keys(manifest);
const nodes = keys.filter((k) => /\/nodes\/\d+\.js$/.test(k));
const layout = nodes.find((k) => k.endsWith("/nodes/0.js"));
const start = keys.filter((k) => manifest[k].isEntry && !nodes.includes(k));
const languages = keys.filter((k) => k.endsWith("/ui.json"));
if (!layout || start.length === 0 || languages.length === 0)
  throw new Error(
    "size-budget: the build's manifest is not laid out as this script expects",
  );

const problems = [];
const check = (what, bytes, budget) => {
  if (bytes > budget)
    problems.push(`${what}: ${bytes} bytes compressed, budget ${budget}`);
};
const frame = total(needed([...start, layout]));
check("the frame of every page", frame, BUDGET.frame);
let largest = { bytes: 0, name: "" };
for (const node of nodes) {
  const files = needed([...start, layout, node]);
  const name = manifest[node].file;
  const bytes = total(files);
  if (bytes > largest.bytes) largest = { bytes, name };
  check(name, bytes, BUDGET.page);
  const built = languages.filter((k) => files.has(k));
  if (built.length)
    problems.push(
      `${name}: downloads ${built.length} language(s) nobody asked for`,
    );
}
for (const key of languages) check(key, size(key), BUDGET.language);

console.log(
  `size-budget: frame ${frame}, largest page ${largest.bytes} (${largest.name}), largest language ${Math.max(...languages.map(size))}, compressed bytes`,
);
if (problems.length) {
  console.error(problems.join("\n"));
  process.exit(1);
}
