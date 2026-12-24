// The browser suite's `test` when coverage is measured (WPM-T803): `playwright.coverage.config.ts` maps "@playwright/test" to this file, so no spec
// changes. Each page's executed ranges are written to `coverage/browser/`, and `scripts/coverage.mjs` joins them with the unit tests' figure.
// The real package is named by its path, because its name leads back here.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  test as base,
  type Page,
} from "../../node_modules/@playwright/test/index.mjs";

export * from "../../node_modules/@playwright/test/index.mjs";

const OUT = join(import.meta.dirname, "..", "..", "coverage", "browser");
let count = 0;

export const test = base.extend<{ page: Page }>({
  page: async ({ page }, use, info) => {
    const start = () =>
      page.coverage.startJSCoverage({ resetOnNavigation: false });
    const save = async () => {
      const scripts = await page.coverage.stopJSCoverage();
      const own = scripts
        .filter((s) => new URL(s.url).pathname.startsWith("/_app/"))
        .map((s) => ({
          scriptId: "0",
          url: new URL(s.url).pathname,
          functions: s.functions,
        }));
      if (own.length === 0) return;
      mkdirSync(OUT, { recursive: true });
      writeFileSync(
        join(OUT, `${info.workerIndex}-${count++}.json`),
        JSON.stringify({ result: own }),
      );
    };
    // The browser forgets what a page ran when another document replaces it, so it is written down before each load a test asks for. A load that the
    // page itself starts (signing in, erasing a record) cannot be waited for, and its page's lines are not counted.
    const { goto, reload } = page;
    page.goto = async (...args) => {
      if (page.url() !== "about:blank") {
        await save();
        await start();
      }
      return goto.apply(page, args);
    };
    page.reload = async (...args) => {
      await save();
      await start();
      return reload.apply(page, args);
    };
    await start();
    await use(page);
    if (!page.isClosed()) await save();
  },
});
