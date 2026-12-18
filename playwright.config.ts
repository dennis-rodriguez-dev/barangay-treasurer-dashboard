import { defineConfig } from '@playwright/test';

/**
 * UI tests (M1-09). They run the Svelte UI in a browser with the Rust commands replaced by a
 * synthetic stand-in (`vite --mode e2e`, src/test-support/mock-commands.ts), at the page size a
 * 1366 x 768 screen leaves once the Windows taskbar and title bar are taken. The real rules are
 * tested in Rust; these check the screens: keyboard use, layout, wording, and that nothing
 * leaves the app. See docs/dev/testing.md.
 */
const PORT = 5174;

export default defineConfig({
  testDir: 'tests/ui',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: 0,
  reporter: process.env.CI ? [['list'], ['github']] : 'list',
  use: {
    baseURL: `http://localhost:${PORT}`,
    viewport: { width: 1366, height: 690 },
    trace: 'off',
    launchOptions: process.env.BTD_CHROMIUM_PATH
      ? { executablePath: process.env.BTD_CHROMIUM_PATH }
      : {},
  },
  projects: [{ name: 'chromium', use: { browserName: 'chromium' } }],
  webServer: {
    command: `npx vite --mode e2e --port ${PORT} --strictPort`,
    url: `http://localhost:${PORT}`,
    reuseExistingServer: !process.env.CI,
    timeout: 60_000,
  },
});
