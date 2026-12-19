// @vitest-environment node
// The paged loader's own state (WPM-T705): a "show more" that a refresh overtakes leaves the button usable.

import { describe, expect, it } from "vitest";

import type { Page } from "../../src/lib/api/client";
import { createPagedLoader } from "../../src/lib/paged.svelte";

describe("createPagedLoader", () => {
  it("lets a refresh overtake a held next page, and never appends its rows", async () => {
    let release!: (page: Page<string>) => void;
    let hold = true;
    const loader = createPagedLoader<string>(() => async (_limit, cursor) => {
      if (cursor === null) return { items: ["a"], next: "c1" };
      if (!hold) return { items: ["b"], next: null };
      return new Promise<Page<string>>((resolve) => (release = resolve));
    });
    await loader.load();
    const held = loader.showMore();
    expect(loader.loadingMore).toBe(true);
    await loader.load();
    expect(loader.loadingMore).toBe(false);
    release({ items: ["stale"], next: null });
    await held;
    expect(loader.items).toEqual(["a"]);
    expect(loader.loadingMore).toBe(false);
    hold = false;
    await loader.showMore();
    expect(loader.items).toEqual(["a", "b"]);
  });
});
