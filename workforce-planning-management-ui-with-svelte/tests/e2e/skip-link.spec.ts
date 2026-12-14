// The skip link (WPM-T724, WPM-R121; WCAG 2.4.1): the first thing the Tab key reaches on every page, hidden until then,
// in the reader's language, and it moves focus to the main landmark. The API is stubbed; an unstubbed call 404s loudly.

import { expect, test, type Page } from "@playwright/test";
import { stubSignedIn } from "./support";

async function theme(page: Page, name: "light" | "dark") {
  await page.emulateMedia({ colorScheme: name });
  await page.addInitScript((t) => {
    try {
      localStorage.setItem("mxi.wpm.theme", t);
    } catch {
      /* a blocked store only leaves the default theme */
    }
  }, name);
}

async function themed(page: Page, name: "light" | "dark") {
  await page.waitForFunction(
    (t) =>
      document.documentElement.dataset.theme === t &&
      [...document.styleSheets].some((s) =>
        (s.href ?? "").endsWith(`/assets/themes/${t}.css`),
      ),
    name,
  );
}

test.describe("Skip link", () => {
  test.beforeEach(async ({ page }) => {
    await stubSignedIn(page);
  });

  test("is the first stop of the Tab key, shows on focus and moves focus to the main landmark", async ({
    page,
  }) => {
    await page.goto("/help");
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    const link = page.getByTestId("skip-link");
    await expect(link).toHaveText("Skip to main content");
    await expect(link).toHaveAttribute("href", "#main");
    // Until the keyboard reaches it, it is off the top of the page.
    const hidden = await link.boundingBox();
    expect((hidden?.y ?? 0) + (hidden?.height ?? 0)).toBeLessThanOrEqual(0);

    await page.keyboard.press("Tab");
    await expect(link).toBeFocused();
    await expect(link).toBeInViewport({ ratio: 1 });
    const shown = await link.boundingBox();
    expect(shown?.y ?? -1).toBeGreaterThanOrEqual(0);

    await page.keyboard.press("Enter");
    const main = page.locator("main#main");
    await expect(main).toBeFocused();
    await expect(page.getByRole("main")).toHaveCount(1);
    // No fragment is added: the address is still the page's own.
    expect(new URL(page.url()).hash).toBe("");
    // The next Tab goes on from inside the page, not back to the header.
    await page.keyboard.press("Tab");
    expect(
      await page.evaluate(
        () => document.activeElement?.closest("main, footer") !== null,
      ),
    ).toBe(true);
  });

  test("is in the reader's language, and at the start edge right to left", async ({
    page,
  }) => {
    await page.goto("/cy-001/help");
    await expect(page.getByTestId("skip-link")).toHaveText(
      "Neidio i'r prif gynnwys",
    );
    await page.goto("/ar-001/help");
    const link = page.getByTestId("skip-link");
    await expect(link).toHaveText("تخطَّ إلى المحتوى الرئيسي");
    await page.keyboard.press("Tab");
    await expect(link).toBeFocused();
    const box = await link.boundingBox();
    const width = page.viewportSize()?.width ?? 0;
    // Start edge in Arabic is the right-hand side.
    expect((box?.x ?? 0) + (box?.width ?? 0)).toBeGreaterThan(width / 2);
  });

  for (const name of ["light", "dark"] as const)
    test(`look at it focused (${name})`, async ({ page }) => {
      await theme(page, name);
      await page.goto("/help");
      await themed(page, name);
      await page.keyboard.press("Tab");
      await expect(page.getByTestId("skip-link")).toBeFocused();
      // The link slides in; wait until it has stopped before the picture.
      await expect(page.getByTestId("skip-link")).toBeInViewport({ ratio: 1 });
      await page.screenshot({
        path: `test-results/skip-link-${name}.png`,
        clip: { x: 0, y: 0, width: 900, height: 220 },
      });
      await page.setViewportSize({ width: 390, height: 844 });
      await expect(page.getByTestId("skip-link")).toBeInViewport({ ratio: 1 });
      await page.screenshot({
        path: `test-results/skip-link-${name}-390.png`,
        clip: { x: 0, y: 0, width: 390, height: 220 },
      });
    });
});
