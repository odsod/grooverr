import { defineConfig, devices } from "@playwright/test";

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
    { name: "computer", use: { ...devices["Desktop Chrome"] } },
    { name: "phone", use: { ...devices["Pixel 7"] } },
  ],
});
