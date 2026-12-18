// @vitest-environment node
// The same-origin proof for the API proxy (WPM-R299, WPM-D238): the matrix over Fetch Metadata and Origin.

import { describe, expect, it } from "vitest";

import {
  checkBodyType,
  checkSameOrigin,
} from "../../src/lib/server/same-origin";

const OWN = "https://wpm.example";
const h = (init: Record<string, string>) => new Headers(init);

describe("Sec-Fetch-Site", () => {
  const writes = ["POST", "PUT", "PATCH", "DELETE"];
  for (const method of writes) {
    it(`${method}: same-origin passes; same-site, cross-site and none are refused`, () => {
      expect(
        checkSameOrigin(method, h({ "sec-fetch-site": "same-origin" }), OWN).ok,
      ).toBe(true);
      for (const site of ["same-site", "cross-site", "none", "bogus"]) {
        expect(
          checkSameOrigin(method, h({ "sec-fetch-site": site }), OWN),
        ).toEqual({
          ok: false,
          status: 403,
          code: "not_same_origin",
        });
      }
    });
  }
  it("GET and HEAD always pass, whatever the site", () => {
    for (const method of ["GET", "HEAD", "get"]) {
      expect(
        checkSameOrigin(method, h({ "sec-fetch-site": "cross-site" }), OWN).ok,
      ).toBe(true);
      expect(checkSameOrigin(method, h({}), OWN).ok).toBe(true);
    }
  });
  it("Fetch Metadata wins over Origin: a cross-site request cannot borrow a matching Origin", () => {
    const headers = h({ "sec-fetch-site": "cross-site", origin: OWN });
    expect(checkSameOrigin("POST", headers, OWN).ok).toBe(false);
  });
});

describe("Origin alone, when the browser sends no Fetch Metadata", () => {
  it("passes only an Origin equal to the configured one", () => {
    expect(checkSameOrigin("POST", h({ origin: OWN }), OWN).ok).toBe(true);
    expect(checkSameOrigin("POST", h({ origin: `${OWN}/` }), OWN).ok).toBe(
      true,
    );
  });
  it("refuses another origin, another scheme or port, a sibling host, null, garbage, and nothing at all", () => {
    for (const origin of [
      "https://evil.example",
      "http://wpm.example",
      "https://wpm.example:8443",
      "https://evil.wpm.example",
      "https://wpm.example.evil.example",
      "null",
      "not a url",
    ]) {
      expect(checkSameOrigin("DELETE", h({ origin }), OWN).ok).toBe(false);
    }
    expect(checkSameOrigin("DELETE", h({}), OWN).ok).toBe(false);
  });
  it("refuses everything when the configured origin is not an origin", () => {
    expect(checkSameOrigin("POST", h({ origin: OWN }), "").ok).toBe(false);
  });
});

describe("the body type", () => {
  it("accepts JSON, with or without a parameter, and any type for an empty body", () => {
    expect(checkBodyType("application/json", 10).ok).toBe(true);
    expect(checkBodyType("Application/JSON; charset=utf-8", 10).ok).toBe(true);
    expect(checkBodyType(null, 0).ok).toBe(true);
    expect(checkBodyType("text/plain", 0).ok).toBe(true);
  });
  it("refuses a body of another type or of none, with 415", () => {
    for (const type of [
      null,
      "text/plain",
      "application/x-www-form-urlencoded",
      "multipart/form-data; boundary=x",
      "application/jsonp",
    ]) {
      expect(checkBodyType(type, 5)).toEqual({
        ok: false,
        status: 415,
        code: "unsupported_media_type",
      });
    }
  });
});
