// Unit tests for the /verify BFF server load function (WPM-T803).
import { describe, expect, it, vi } from "vitest";
import { actions, load } from "../../src/routes/verify/+page.server";
import { actions as signinActions } from "../../src/routes/signin/+page.server";

// This browser asked for the link: the pending sign-in's cookie is there.
const cookies = {
  get: vi.fn().mockReturnValue("1"),
  set: vi.fn(),
  delete: vi.fn(),
} as unknown as Parameters<typeof load>[0]["cookies"];

// Another browser, which asked for nothing.
const strangers = () =>
  ({ get: vi.fn(), set: vi.fn(), delete: vi.fn() }) as unknown as Parameters<
    typeof load
  >[0]["cookies"];

const signedIn = () =>
  new Response(null, {
    status: 200,
    headers: { "set-cookie": "__Host-mxi_session=sid999; Path=/" },
  });

describe("verify load", () => {
  it("returns noSession when upstream is ok without a session cookie", async () => {
    const result = await load({
      url: new URL("https://wpm.example.org/verify?token=abc"),
      fetch: vi.fn().mockResolvedValue(new Response(null, { status: 200 })),
      cookies,
    } as unknown as Parameters<typeof load>[0]);
    expect(result).toEqual({
      error: "noSession",
      title: "Sign-in link — Workforce Planning Management",
    });
  });

  it("sets the session cookie and redirects home on success", async () => {
    const upstream = new Response(null, {
      status: 200,
      headers: { "set-cookie": "__Host-mxi_session=sid999; Path=/" },
    });
    await expect(
      load({
        url: new URL("https://wpm.example.org/verify?token=abc"),
        fetch: vi.fn().mockResolvedValue(upstream),
        cookies,
      } as unknown as Parameters<typeof load>[0]),
    ).rejects.toMatchObject({ status: 303, location: "/" });
    expect(cookies.set).toHaveBeenCalledWith(
      "__Host-mxi_session",
      "sid999",
      expect.objectContaining({ httpOnly: true, secure: true }),
    );
  });

  it("spends nothing and signs nobody in, in a browser that did not ask, until the person continues", async () => {
    const jar = strangers();
    const fetch = vi.fn().mockResolvedValue(signedIn());
    const event = {
      url: new URL("https://wpm.example.org/verify?token=abc"),
      fetch,
      cookies: jar,
    };
    await expect(
      load(event as unknown as Parameters<typeof load>[0]),
    ).resolves.toMatchObject({ confirm: true });
    expect(fetch).not.toHaveBeenCalled();
    expect(jar.set).not.toHaveBeenCalled();
    await expect(
      actions.default(
        event as unknown as Parameters<typeof actions.default>[0],
      ),
    ).rejects.toMatchObject({ status: 303, location: "/" });
    expect(jar.set).toHaveBeenCalledWith(
      "__Host-mxi_session",
      "sid999",
      expect.objectContaining({ httpOnly: true }),
    );
  });

  it("asking for a link marks this browser as the one that asked", async () => {
    const jar = strangers();
    await signinActions.default({
      request: new Request("https://wpm.example.org/en-001/signin", {
        method: "POST",
        body: new URLSearchParams({ email: "person@example.org" }),
      }),
      fetch: vi.fn().mockResolvedValue(new Response("{}", { status: 200 })),
      url: new URL("https://wpm.example.org/en-001/signin"),
      cookies: jar,
    } as unknown as Parameters<typeof signinActions.default>[0]);
    expect(jar.set).toHaveBeenCalledWith(
      "__Host-wpm_signin",
      "1",
      expect.objectContaining({
        httpOnly: true,
        secure: true,
        sameSite: "lax",
        path: "/",
      }),
    );
  });
});
