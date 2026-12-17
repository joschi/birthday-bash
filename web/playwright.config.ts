import { defineConfig, devices } from '@playwright/test';

const measureFrameRate = process.env.BIRTHDAY_BASH_CHROME_PERF === '1';
const chromium = measureFrameRate
  ? { channel: 'chrome', headless: false }
  : { launchOptions: { args: ['--use-gl=angle', '--use-angle=swiftshader'] } };

function stageReady(urlVariable: string): RegExp {
  return new RegExp(
    String.raw`Stage +\(/stage\): (?<${urlVariable}>http://127\.0\.0\.1:\d+)/stage`,
  );
}

function stageServer(urlVariable: string) {
  return {
    command: 'node tests/serve-e2e.mjs',
    wait: { stdout: stageReady(urlVariable) },
    gracefulShutdown: { signal: 'SIGTERM' as const, timeout: 2000 },
    timeout: 30_000,
  };
}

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
      // When both projects run together, they share one Stage.
      dependencies: ['chromium'],
      use: { ...devices['iPhone 13'] },
    },
  ],
  webServer: [
    stageServer('playwright_test_base_url'),
    {
      command: 'node tests/serve-e2e.mjs --pin',
      wait: {
        stdout: /Host +\(\/host\): (?<birthday_bash_pin_url>http:\/\/127\.0\.0\.1:\d+)\/host \(PIN: (?<birthday_bash_test_pin>\d{4})\)/,
      },
      gracefulShutdown: { signal: 'SIGTERM', timeout: 2000 },
      timeout: 30_000,
    },
    stageServer('birthday_bash_show_url'),
    stageServer('birthday_bash_four_leg_url'),
    stageServer('birthday_bash_winged_url'),
    stageServer('birthday_bash_load_url'),
  ],
});
