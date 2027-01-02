import { defineConfig } from "@playwright/test";

/** Makes the pictures of the README again: `mise run web:screenshots`. */
export default defineConfig({
  testDir: ".",
  timeout: 60_000,
  reporter: "line",
  outputDir: "../../target/screenshots",
});
