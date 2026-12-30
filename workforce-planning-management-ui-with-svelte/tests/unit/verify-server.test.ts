// Unit tests for the /verify BFF server load function (WPM-T803).
import { describe, expect, it, vi } from "vitest";
import { load } from "../../src/routes/verify/+page.server";

const cookies = { set: vi.fn() } as unknown as Parameters<
  typeof load
>[0]["cookies"];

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
});
