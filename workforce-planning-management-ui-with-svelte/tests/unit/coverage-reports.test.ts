// @vitest-environment node
import { describe, expect, it } from "vitest";
import {
  mkdtempSync,
  mkdirSync,
  writeFileSync,
  copyFileSync,
  rmSync,
} from "node:fs";
import { join } from "node:path";
import { spawnSync } from "node:child_process";

describe("coverage inputs (WPM-T831)", () => {
  it("rejects an empty unit report and an unmapped browser report", () => {
    const root = mkdtempSync(join(process.cwd(), ".coverage-fixture-"));
    try {
      for (const dir of ["scripts", "coverage/unit", "coverage/browser"])
        mkdirSync(join(root, dir), { recursive: true });
      const script = join(root, "scripts/coverage.mjs");
      copyFileSync("scripts/coverage.mjs", script);
      const unit = join(root, "coverage/unit/coverage-final.json");
      writeFileSync(unit, "{}");
      writeFileSync(join(root, "coverage/browser/1.json"), '{"result":[]}');
      const check = () =>
        spawnSync(process.execPath, [script, "--check"], { encoding: "utf8" });
      const empty = check();
      expect(empty.status).toBe(1);
      expect(empty.stderr).toContain("no unit lines");
      writeFileSync(
        unit,
        JSON.stringify({
          [join(root, "src/file.ts")]: {
            statementMap: { 0: { start: { line: 1 } } },
            s: { 0: 1 },
          },
        }),
      );
      const missing = check();
      expect(missing.status).toBe(1);
      expect(missing.stderr).toContain("no executed browser lines");
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  }, 30000);
});

// WPM-R327: count a line once if either suite reached it, and enforce the floor on that union.
it("counts overlapping lines once and accepts complementary unit and browser coverage", () => {
  const root = mkdtempSync(join(process.cwd(), ".coverage-fixture-"));
  try {
    const client = ".svelte-kit/output/client";
    for (const dir of ["scripts", "coverage/unit", "coverage/browser", client])
      mkdirSync(join(root, dir), { recursive: true });
    const script = join(root, "scripts/coverage.mjs");
    copyFileSync("scripts/coverage.mjs", script);
    const code = "const a = 1;\n";
    writeFileSync(join(root, client, "page.js"), code);
    // The first line of the browser bundle maps to the first line of the source.
    writeFileSync(
      join(root, client, "page.js.map"),
      JSON.stringify({
        version: 3,
        names: [],
        sources: ["../../../src/file.ts"],
        sourcesContent: [code + "const b = 2;\n"],
        mappings: "AAAA",
      }),
    );
    writeFileSync(
      join(root, "coverage/browser/1.json"),
      JSON.stringify({
        result: [
          {
            scriptId: "1",
            url: "/page.js",
            functions: [
              {
                functionName: "",
                isBlockCoverage: true,
                ranges: [{ startOffset: 0, endOffset: code.length, count: 1 }],
              },
            ],
          },
        ],
      }),
    );
    const check = (unitLine: number) => {
      writeFileSync(
        join(root, "coverage/unit/coverage-final.json"),
        JSON.stringify({
          [join(root, "src/file.ts")]: {
            statementMap: {
              0: { start: { line: 1 } },
              1: { start: { line: 2 } },
            },
            s: { 0: Number(unitLine === 1), 1: Number(unitLine === 2) },
          },
        }),
      );
      return spawnSync(process.execPath, [script, "--check"], {
        encoding: "utf8",
      });
    };
    const overlap = check(1);
    expect(overlap.stderr).toContain("50.00% is under the floor");
    expect(overlap.status).toBe(1);
    const complementary = check(2);
    expect(complementary.status, complementary.stderr).toBe(0);
    expect(complementary.stdout).toContain("100.00% (2 of 2 lines)");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}, 30000);
