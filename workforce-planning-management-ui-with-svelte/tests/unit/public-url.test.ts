// @vitest-environment node
// The public address is required in production and checked everywhere (WPM-R299).

import { describe, expect, it } from "vitest";

import { publicUrl } from "../../src/env";

describe("publicUrl", () => {
  it("is optional outside production", () => {
    expect(publicUrl("", undefined)).toBe("");
    expect(publicUrl("   ", "development")).toBe("");
    expect(publicUrl("", "demo")).toBe("");
  });

  it("is required when APP_ENV is production, however it is spelt", () => {
    for (const env of ["production", "Production", " production "]) {
      expect(() => publicUrl("", env)).toThrow(
        /must be set when APP_ENV=production/,
      );
      expect(() => publicUrl("  ", env)).toThrow(/must be set/);
    }
  });

  it("passes an http or https address through, in production too", () => {
    expect(publicUrl("https://wpm.example", "production")).toBe(
      "https://wpm.example",
    );
    expect(publicUrl("http://localhost:5173", undefined)).toBe(
      "http://localhost:5173",
    );
  });

  it("refuses a value that is not an address, in any environment", () => {
    for (const bad of [
      "wpm.example",
      "ftp://wpm.example",
      "javascript:alert(1)",
      "/path",
    ]) {
      expect(() => publicUrl(bad, undefined)).toThrow(
        /WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL/,
      );
    }
  });
});
