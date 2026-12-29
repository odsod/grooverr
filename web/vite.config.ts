import tailwindcss from "@tailwindcss/vite";
import { tanstackRouter } from "@tanstack/router-plugin/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

/** The server that `pnpm dev` works with, such as that of `mise run dev`. */
const SERVER = process.env.GROOVERR_URL ?? "http://localhost:9481";

export default defineConfig({
  plugins: [tanstackRouter({ target: "react", autoCodeSplitting: true }), react(), tailwindcss()],
  resolve: { tsconfigPaths: true },
  build: { target: "baseline-widely-available", assetsInlineLimit: 0 },
  server: {
    // `Host` stays that of the page, so the check of `Origin` in the server passes (ADR-0012).
    proxy: { "^/(grooverr\\.v1\\.|media/|uploads/|docs|ping)": { target: SERVER, changeOrigin: false } },
  },
  test: { include: ["src/**/*.test.ts"] },
});
