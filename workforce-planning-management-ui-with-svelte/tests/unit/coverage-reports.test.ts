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
