// The interface's line coverage, from its unit and browser tests together (WPM-R327, WPM-T803). Run by `npm run coverage`, after
//
//   vitest run --coverage                              → coverage/unit/coverage-final.json
//   playwright test -c playwright.coverage.config.ts   → coverage/browser/*.json, and the build they ran
//
// A line counts when a statement begins on it, in either measure, and is covered when either ran it. `--check` fails under the floor.
import { mergeProcessCovs } from "@bcoe/v8-coverage";
import { convert } from "ast-v8-to-istanbul";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseAstAsync } from "vite";

/** Per cent of lines. Raise it with the figure; never lower it. */
const FLOOR = 96.35;

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const client = join(root, ".svelte-kit", "output", "client");
const read = (path) => JSON.parse(readFileSync(path, "utf8"));

/** file (from the root) → line → true when a statement on it ran */
const lines = new Map();
const add = (path, file) => {
  const name = relative(root, path);
  if (!/^src\/.*\.(ts|svelte)$/.test(name) || name.endsWith(".d.ts")) return;
  const seen = lines.get(name) ?? new Map();
  lines.set(name, seen);
  let ran = false;
  for (const [id, range] of Object.entries(file.statementMap)) {
    const line = range.start.line;
    if (line) seen.set(line, (seen.get(line) ?? false) || file.s[id] > 0);
    if (line && file.s[id] > 0) ran = true;
  }
  return ran;
};

const unit = join(root, "coverage", "unit", "coverage-final.json");
if (!existsSync(unit))
  throw new Error(
    `no ${relative(root, unit)}: run the unit tests with --coverage first`,
  );
for (const [path, file] of Object.entries(read(unit))) add(path, file);
const total = () => {
  let all = 0;
  let ran = 0;
  for (const seen of lines.values())
    for (const covered of seen.values()) {
      all += 1;
      if (covered) ran += 1;
    }
  return { all, ran, per: (100 * ran) / all };
};
const show = (name, { all, ran, per }) =>
  console.log(`${name}: ${per.toFixed(2)}% (${ran} of ${all} lines)`);
if (!total().all) throw new Error("coverage: no unit lines measured");
show("unit tests", total());

const browser = join(root, "coverage", "browser");
const parts = existsSync(browser)
  ? readdirSync(browser).filter((f) => f.endsWith(".json"))
  : [];
if (parts.length === 0)
  throw new Error(
    "no coverage/browser/*.json: run the browser tests with playwright.coverage.config.ts first",
  );
// Merged a hundred at a time: one page's record is a few megabytes.
let merged = { result: [] };
for (let i = 0; i < parts.length; i += 100)
  merged = mergeProcessCovs([
    merged,
    ...parts.slice(i, i + 100).map((f) => read(join(browser, f))),
  ]);
let mapped = false;
for (const script of merged.result) {
  const file = join(client, script.url);
  if (!existsSync(`${file}.map`)) continue;
  const code = readFileSync(file, "utf8");
  const sourceMap = read(`${file}.map`);
  const found = await convert({
    code,
    sourceMap,
    coverage: { url: `file://${file}`, functions: script.functions },
    ast: await parseAstAsync(code),
  });
  for (const [path, data] of Object.entries(found)) {
    const source = resolve(dirname(file), path);
    if (add(source, data)) mapped = true;
  }
}
if (!mapped)
  throw new Error(
    "coverage: no executed browser lines mapped to application sources",
  );
const both = total();
if (!Number.isFinite(both.per)) throw new Error("coverage: invalid percentage");
show(`unit and browser tests (${parts.length} pages)`, both);

const table = [...lines].map(([name, seen]) => {
  const missed = [...seen]
    .filter(([, covered]) => !covered)
    .map(([line]) => line);
  return { name, all: seen.size, missed: missed.sort((a, b) => a - b) };
});
writeFileSync(
  join(root, "coverage", "lines.json"),
  JSON.stringify(table, null, 1),
);
table.sort((a, b) => b.missed.length - a.missed.length);
for (const { name, all, missed } of table.slice(0, 25))
  if (missed.length)
    console.log(`  ${missed.length} of ${all} not run  ${name}`);

if (process.argv.includes("--check") && both.per < FLOOR) {
  console.error(
    `coverage: ${both.per.toFixed(2)}% is under the floor of ${FLOOR}%`,
  );
  process.exit(1);
}
