import adapter from "@sveltejs/adapter-node";
import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";
import { sveltekit } from "@sveltejs/kit/vite";
import { svelteTesting } from "@testing-library/svelte/vite";
import { defineConfig } from "vitest/config";

export default defineConfig({
  // `svelteTesting()` selects Svelte's browser/client resolve condition so
  // components mount client-side under jsdom (rather than SSR), and wires
  // testing-library auto-cleanup. It only affects the vitest run.
  plugins: [
    sveltekit({
      preprocess: vitePreprocess(),
      adapter: adapter(),
      // Nonces and hashes for SvelteKit's own inline scripts are added
      // automatically; nothing else may run (WPM-R73).
      csp: {
        mode: "auto",
        directives: {
          "default-src": ["self"],
          "script-src": ["self"],
          // Svelte sets inline `style` attributes.
          "style-src": ["self", "unsafe-inline"],
          "img-src": ["self", "data:"],
          "font-src": ["self", "data:"],
          "connect-src": ["self"],
          "object-src": ["none"],
          "base-uri": ["self"],
          "form-action": ["self"],
          "frame-ancestors": ["none"],
        },
      },
    }),
    svelteTesting(),
  ],
  server: { port: 5173, strictPort: false },
  // Only to measure what the browser suite runs (`playwright.coverage.config.ts`): never set for a build that ships.
  build:
    process.env.WPM_COVERAGE === "1" ? { sourcemap: true, minify: false } : {},
  test: {
    include: ["tests/unit/**/*.{test,spec}.{ts,js}"],
    environment: "jsdom",
    globals: true,
    coverage: {
      provider: "v8",
      // Every source file counts, whether a test loads it or not. The generated API types hold no code.
      include: ["src/**/*.{ts,svelte}"],
      exclude: ["src/**/*.d.ts"],
      reporter: ["json"],
      reportsDirectory: "coverage/unit",
    },
    // the package's dist/index.js imports "./label-pack" without an extension, which Node's ESM loader refuses
    server: {
      deps: { inline: ["@lilydesignsystem/svelte-locale-translations"] },
    },
  },
});
