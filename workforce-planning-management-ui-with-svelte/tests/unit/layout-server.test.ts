// @vitest-environment node
// Root sign-in gate in src/routes/+layout.server.ts (WPM-T38, WPM-T803).
import { describe, expect, it, vi } from "vitest";

vi.mock("@sveltejs/kit", () => ({
  redirect: (status: number, location: string) => {
    throw { status, location };
  },
}));

import { load } from "../../src/routes/+layout.server";

function call(
  pathname: string,
  sessionId: string | null,
  acceptLanguage = "de-DE,de;q=0.9",
) {
  return load({
    locals: { sessionId },
    url: new URL(`https://wpm.example${pathname}`),
    request: new Request(`https://wpm.example${pathname}`, {
      headers: { "accept-language": acceptLanguage },
    }),
  } as Parameters<typeof load>[0]);
}

describe("root +layout.server.ts load", () => {
  it("allows signed-out visitors onto public paths and negotiates fallback locale", () => {
    expect(call("/", null, "fr-FR,fr;q=0.9")).toEqual({
      signedIn: false,
      demo: false,
      fallbackLocale: "fr-001",
    });
    expect(call("/cy-001/signin", null, "en-GB")).toEqual({
      signedIn: false,
      demo: false,
      fallbackLocale: "en-gb",
    });
  });

  it("redirects signed-out visitors on protected routes to the locale signin page", () => {
    let thrown: unknown;
    try {
      call("/de-001/workers", null);
    } catch (err) {
      thrown = err;
    }
    expect(thrown).toEqual({
      status: 303,
      location: "/de-001/signin",
    });

    let bareThrown: unknown;
    try {
      call("/workers", null);
    } catch (err) {
      bareThrown = err;
    }
    expect(bareThrown).toEqual({
      status: 303,
      location: "/en-001/signin",
    });
  });

  it("marks signed-in sessions and negotiates locale", () => {
    expect(call("/en-001/workers", "real-session-id", "en-GB")).toEqual({
      signedIn: true,
      demo: false,
      fallbackLocale: "en-gb",
    });
  });
});
