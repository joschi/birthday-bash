import { defineConfig, devices } from '@playwright/test';

const measureFrameRate = process.env.BIRTHDAY_BASH_CHROME_PERF === '1';
const chromium = measureFrameRate
  ? { channel: 'chrome', headless: false }
  : { launchOptions: { args: ['--use-gl=angle', '--use-angle=swiftshader'] } };

export default defineConfig({
  testDir: './tests',
  outputDir: `test-results/${process.pid}`,
  timeout: 30_000,
  workers: process.env.CI ? 1 : undefined,
  use: { trace: process.env.CI ? 'retain-on-failure' : 'off' },
  projects: [
    {
      name: 'chromium',
      testIgnore: ['**/join-webkit.spec.ts', '**/stage-load.spec.ts'],
      use: { browserName: 'chromium', ...chromium },
    },
    {
      name: 'chromium-load',
      testMatch: '**/stage-load.spec.ts',
      use: { browserName: 'chromium', ...chromium },
    },
    {
      name: 'webkit',
      testMatch: '**/join-webkit.spec.ts',
      use: { ...devices['iPhone 13'] },
    },
  ],
});
