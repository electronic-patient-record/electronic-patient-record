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
      csp: {
        // Nonces for dynamically rendered pages, hashes for prerendered
        // ones; SvelteKit adds them to script-src and style-src.
        mode: "auto",
        directives: {
          "default-src": ["self"],
          "script-src": ["self"],
          "style-src": ["self"],
          // Style ATTRIBUTES: only the one value SvelteKit's own screen-reader
          // announcer (`#svelte-announcer`) sets, allowed by its hash
          // (`unsafe-hashes` is what lets a hash cover an attribute). Found on
          // 2026-10-18 by removing the old blanket 'unsafe-inline': every
          // route reported exactly this one violation and nothing else (no Lily
          // widget or page sets a style attribute). If SvelteKit changes that
          // string, tests/e2e/smoke.spec.ts fails on every route;
          // recompute with: printf '%s' '<style value>' | openssl dgst -sha256 -binary | base64
          "style-src-attr": [
            "unsafe-hashes",
            "sha256-S8qMpvofolR8Mpjy4kQvEm7m1q8clzU4dfDH0AmvZjo=",
          ],
          "img-src": ["self", "data:", "blob:"],
          "font-src": ["self"],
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
  test: {
    include: ["tests/unit/**/*.{test,spec}.{ts,js}"],
    environment: "jsdom",
    setupFiles: ["tests/unit/setup.ts"],
    globals: true,
    coverage: {
      provider: "v8",
      include: ["src/lib/**/*.ts"],
      reporter: ["text-summary", "lcov"],
      // Floors sit just under the figures measured on 2026-12-22 (lines 99.23, branches 95.36; 92.17 and 86.57 on
      // 2026-10-30). A floor may rise; lowering one needs a written reason. Only these files are measured: the pages and
      // components are reached by the browser tests, which measure nothing (AD-35).
      thresholds: { lines: 98, branches: 94 },
    },
  },
});
