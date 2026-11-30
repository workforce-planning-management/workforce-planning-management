import { tick } from "svelte";
// The role picker asks for a framework's role profiles once. It once asked again after every answer when
// the answer was empty (it read the list's length in its own effect), which on a service with no profiles
// for the framework sent hundreds of requests a second.

import { render, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";

import RolePicker from "../../src/lib/components/RolePicker.svelte";

afterEach(() => vi.unstubAllGlobals());

describe("RolePicker", () => {
  it("asks for the profiles once, even when there are none", async () => {
    let asked = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => {
        asked += 1;
        return new Response("[]", {
          status: 200,
          headers: { "content-type": "application/json" },
        });
      }),
    );
    render(RolePicker, { framework: "uk-gdad-pcf", onpick: () => {} });
    await waitFor(() => expect(asked).toBeGreaterThan(0));
    // A loop would show as more asks: let the component settle many times over, by turns, not by a clock.
    for (let turn = 0; turn < 50; turn += 1) await tick();
    expect(asked).toBe(1);
  });
});
