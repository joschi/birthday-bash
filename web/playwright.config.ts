import { defineConfig, devices } from '@playwright/test';

function stageReady(urlVariable: string): RegExp {
  return new RegExp(
    String.raw`Stage +\(/stage\): (?<${urlVariable}>http://127\.0\.0\.1:\d+)/stage`,
  );
}

export default defineConfig({
  testDir: './tests',
  outputDir: `test-results/${process.pid}`,
  timeout: 30_000,
  projects: [
    {
      name: 'chromium',
      testIgnore: '**/join-webkit.spec.ts',
      use: {
        browserName: 'chromium',
        launchOptions: {
          args: ['--use-gl=angle', '--use-angle=swiftshader'],
        },
      },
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
    {
      command: 'node tests/serve-e2e.mjs',
      wait: {
        stdout: stageReady('playwright_test_base_url'),
      },
      gracefulShutdown: { signal: 'SIGTERM', timeout: 2000 },
      timeout: 30_000,
    },
    {
      command: 'node tests/serve-e2e.mjs --pin',
      wait: {
        stdout: /Host +\(\/host\): (?<birthday_bash_pin_url>http:\/\/127\.0\.0\.1:\d+)\/host \(PIN: (?<birthday_bash_test_pin>\d{4})\)/,
      },
      gracefulShutdown: { signal: 'SIGTERM', timeout: 2000 },
      timeout: 30_000,
    },
    {
      command: 'node tests/serve-e2e.mjs',
      wait: {
        stdout: stageReady('birthday_bash_show_url'),
      },
      gracefulShutdown: { signal: 'SIGTERM', timeout: 2000 },
      timeout: 30_000,
    },
  ],
});
