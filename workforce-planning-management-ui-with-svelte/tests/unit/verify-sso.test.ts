// Unit tests for the /verify/sso BFF load function — mirrors
// tests/unit/verify.test.ts exactly, one query param renamed
// (`code` not `token`) and one error message. See that file's own
// comment for why this bypasses Playwright entirely.
import { describe, expect, it, vi } from "vitest";
import { load } from "../../src/routes/verify/sso/+page.server";
import { GET } from "../../src/routes/signin/sso/+server";

// This browser began the sign-in: its cookie is there.
const cookies = {
  get: vi.fn().mockReturnValue("1"),
  set: vi.fn(),
  delete: vi.fn(),
} as unknown as Parameters<typeof load>[0]["cookies"];

describe("verify/sso load", () => {
  it("returns missingToken when no code is present", async () => {
    const result = await load({
      url: new URL("http://localhost/verify/sso"),
      fetch: vi.fn(),
      cookies,
    } as unknown as Parameters<typeof load>[0]);
    expect(result).toEqual({
      error: "missingToken",
      title: "Sign-in link — Workforce Planning Management",
    });
  });

  it("returns serviceUnavailable when the upstream fetch rejects", async () => {
    const result = await load({
      url: new URL("http://localhost/verify/sso?code=abc"),
      fetch: vi.fn().mockRejectedValue(new Error("fetch failed")),
      cookies,
    } as unknown as Parameters<typeof load>[0]);
    expect(result).toEqual({ error: "serviceUnavailable" });
  });

  it("returns invalidToken when the upstream responds not-ok", async () => {
    const result = await load({
      url: new URL("http://localhost/verify/sso?code=abc"),
      fetch: vi.fn().mockResolvedValue(new Response(null, { status: 401 })),
      cookies,
    } as unknown as Parameters<typeof load>[0]);
    expect(result).toEqual({
      error: "invalidToken",
      title: "Sign-in link — Workforce Planning Management",
    });
  });

  it("sets the session cookie and redirects home on success", async () => {
    const upstream = new Response(null, {
      status: 200,
      headers: { "set-cookie": "__Host-mxi_session=sid123; Path=/" },
    });
    await expect(
      load({
        url: new URL("https://wpm.example.org/verify/sso?code=abc"),
        fetch: vi.fn().mockResolvedValue(upstream),
        cookies,
      } as unknown as Parameters<typeof load>[0]),
    ).rejects.toMatchObject({ status: 303, location: "/" });
    expect(cookies.set).toHaveBeenCalledWith(
      "__Host-mxi_session",
      "sid123",
      expect.objectContaining({ httpOnly: true, secure: true }),
    );
  });

  it("on plain http on this machine, keeps the session in the cookie Safari accepts", async () => {
    vi.stubEnv("APP_ENV", "local"); // an opt-in by environment name (WPM-T688)
    const upstream = new Response(null, {
      status: 200,
      headers: { "set-cookie": "__Host-mxi_session=sid123; Path=/" },
    });
    await expect(
      load({
        url: new URL("http://localhost:4520/verify/sso?code=abc"),
        fetch: vi.fn().mockResolvedValue(upstream),
        cookies,
      } as unknown as Parameters<typeof load>[0]),
    ).rejects.toMatchObject({ status: 303 });
    expect(cookies.set).toHaveBeenCalledWith(
      "mxi_session",
      "sid123",
      expect.objectContaining({ httpOnly: true, secure: false }),
    );
    vi.unstubAllEnvs();
  });

  it("in a browser that began no sign-in, spends no code until the person continues", async () => {
    const fetch = vi.fn();
    await expect(
      load({
        url: new URL("https://wpm.example.org/verify/sso?code=abc"),
        fetch,
        cookies: { get: vi.fn(), set: vi.fn(), delete: vi.fn() },
      } as unknown as Parameters<typeof load>[0]),
    ).resolves.toMatchObject({ confirm: true });
    expect(fetch).not.toHaveBeenCalled();
  });

  it("starting SSO marks this browser as the one that began", async () => {
    const set = vi.fn();
    await GET({
      url: new URL("https://wpm.example.org/signin/sso"),
      cookies: { set },
    } as unknown as Parameters<typeof GET>[0]);
    expect(set).toHaveBeenCalledWith(
      "__Host-wpm_signin",
      "1",
      expect.objectContaining({ httpOnly: true, secure: true }),
    );
  });
});
