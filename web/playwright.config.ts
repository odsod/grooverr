import { defineConfig, devices } from "@playwright/test";

const BENCH = "preview-sync.spec.ts";

/** Whole flows in the real program, with the page that it contains (ADR-0015). `mise run test:web` builds both first. */
export default defineConfig({
  testDir: "e2e",
  fullyParallel: true,
  forbidOnly: true,
  // A test that passes only the second time is a fault.
  retries: 0,
  timeout: 20_000,
  reporter: "dot",
  use: { trace: "retain-on-failure" },
  projects: [
    { name: "computer", testIgnore: BENCH, use: { ...devices["Desktop Chrome"] } },
    { name: "phone", testIgnore: BENCH, use: { ...devices["Pixel 7"] } },
    // It measures milliseconds, so nothing else may run beside it. Alone: `playwright test --project=bench --no-deps`.
    {
      name: "bench",
      testMatch: BENCH,
      use: { ...devices["Desktop Chrome"] },
      dependencies: ["computer", "phone"],
      fullyParallel: false,
      workers: 1,
    },
  ],
});
