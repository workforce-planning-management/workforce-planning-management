import { defineConfig } from "@playwright/test";
import base from "./playwright.config";

// The same browser suite, against a build that keeps its source maps and is not minified, with each page's executed code written down
// (WPM-T803). `npm run coverage` runs it. The build is not the one that ships, so this does not replace `npm run test:e2e`.
const PORT = process.env.PW_PORT ?? "4173";

export default defineConfig({
  ...base,
  tsconfig: "./tests/coverage/tsconfig.json",
  webServer: {
    command: `npx vite build && npm run preview -- --port ${PORT} --strictPort`,
    url: `http://localhost:${PORT}`,
    env: { APP_ENV: process.env.APP_ENV ?? "local", WPM_COVERAGE: "1" },
    // A server that is already there would be the minified build.
    reuseExistingServer: false,
    timeout: 180_000,
  },
});
