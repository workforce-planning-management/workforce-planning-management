// Aspirations: a choice that could not be saved is not left on the page as if it had been (WPM-T824).

import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";

import Aspirations from "../../src/lib/components/Aspirations.svelte";

afterEach(() => vi.unstubAllGlobals());

describe("Aspirations", () => {
  it("shows the visibility that is recorded when a change to it fails", async () => {
    const aspiration = {
      pid: "a1",
      kind: "skill",
      framework: null,
      role_label: null,
      skill: "Welding",
      target_level: 4,
      horizon: "within_1y",
      note: null,
      status: "active",
      visibility: "private",
      on_behalf: false,
      progress: null,
    };
    vi.stubGlobal(
      "fetch",
      vi.fn(async (url: string | URL, init?: RequestInit) => {
        if ((init?.method ?? "GET") !== "GET") {
          return Response.json({ code: "internal" }, { status: 500 });
        }
        return String(url).endsWith("/skills")
          ? Response.json([])
          : Response.json({
              viewer_is_the_person: true,
              aspirations: [aspiration],
            });
      }),
    );
    render(Aspirations, { workerPid: "w1", mine: true });
    const choice = (await screen.findByLabelText(
      "Who can see this",
    )) as HTMLSelectElement;
    expect(choice.value).toBe("private");
    await fireEvent.change(choice, { target: { value: "everyone" } });
    await waitFor(() => expect(screen.getByTestId("error")).toBeTruthy());
    expect(choice.value).toBe("private");
  });
});
