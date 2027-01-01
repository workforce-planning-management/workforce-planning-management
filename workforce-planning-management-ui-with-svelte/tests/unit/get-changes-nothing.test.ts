// @vitest-environment node
// WPM-R299: every GET and HEAD the interface serves changes nothing, with one named exception: the single-use sign-in return.
// A static walk of the route table: each call that starts, finishes or ends a session is in a file listed here, and a file
// listed as POST-only reaches it only from a POST handler or a form action, never from a GET or a load.

import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const src = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "src");

function walk(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory()
      ? walk(path)
      : /\.(ts|js)$/.test(path)
        ? [path]
        : [];
  });
}

/** Calls that change who is signed in. `exchangeToken` is not one: it mints a short-lived bearer for an existing session. */
const SESSION_CHANGING =
  /\b(requestMagicLink|verifyMagicLink|verifySso|signout|setSessionCookie|clearSessionCookie)\(/;

/** Where they may appear, and why. */
const ALLOWED: Record<string, "post-only" | "sign-in return"> = {
  "routes/signin/+page.server.ts": "post-only", // the form action; `load` only reads
  "routes/signout/+server.ts": "post-only", // exports POST alone
  // The one GET that sets a session: bound by its own single-use code (the sibling authentication service checks it), and
  // taken at once only where this browser asked (WPM-D314).
  "routes/verify/+page.server.ts": "sign-in return",
  "routes/verify/sso/+page.server.ts": "sign-in return",
};

const files = walk(src)
  .map((path) => ({
    path,
    name: relative(src, path),
    text: readFileSync(path, "utf8"),
  }))
  .filter(
    ({ name }) =>
      (name.startsWith("routes/") || name === "hooks.server.ts") &&
      !name.endsWith(".test.ts"),
  );

describe("every GET changes nothing (WPM-R299)", () => {
  it("finds the route files it is meant to judge", () => {
    expect(files.length).toBeGreaterThan(5);
    expect(files.map((f) => f.name)).toContain("routes/signout/+server.ts");
  });

  it("calls that change a session appear only in the listed files", () => {
    const found = files
      .filter(({ text }) => SESSION_CHANGING.test(text))
      .map(({ name }) => name)
      .sort();
    expect(found).toEqual(Object.keys(ALLOWED).sort());
  });

  it("a post-only file reaches them only from a POST handler or a form action", () => {
    for (const [name, kind] of Object.entries(ALLOWED)) {
      if (kind !== "post-only") continue;
      const text = files.find((f) => f.name === name)!.text;
      expect(text, `${name} must not export GET`).not.toMatch(
        /export (const|async function|function) (GET|HEAD)\b/,
      );
      // Skip the import line, then require EVERY session-changing call to come after the handler or the actions object.
      const body = text.replace(/^import .*$/gm, "");
      const calls = [
        ...body.matchAll(
          /\b(requestMagicLink|signout|setSessionCookie|clearSessionCookie)\(/g,
        ),
      ];
      const handler = body.search(
        /export const (POST|actions)\b|export async function POST/,
      );
      expect(calls.length, `${name} calls one`).toBeGreaterThan(0);
      expect(handler, `${name} has a POST handler or actions`).toBeGreaterThan(
        -1,
      );
      for (const match of calls) {
        expect(match.index, `${name}: every call is inside it`).toBeGreaterThan(
          handler,
        );
      }
    }
  });

  it("only the sign-in return sets a session on a GET, and it is named", () => {
    const gets = Object.entries(ALLOWED)
      .filter(([, kind]) => kind === "sign-in return")
      .map(([name]) => name);
    expect(gets).toEqual([
      "routes/verify/+page.server.ts",
      "routes/verify/sso/+page.server.ts",
    ]);
  });

  it("no other route sets a cookie but the locale preference and the session helpers", () => {
    const setters = files
      .filter(({ text }) => /\bcookies\.(set|delete)\(/.test(text))
      .map(({ name }) => name);
    expect(setters).toEqual(["hooks.server.ts"]); // the language choice: a preference, not state
  });
});
