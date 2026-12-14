import { defineConfig, devices } from '@playwright/test';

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
  webServer: {
    command: 'node tests/serve-e2e.mjs',
    wait: {
      stdout: /Stage +\(\/stage\): (?<playwright_test_base_url>http:\/\/127\.0\.0\.1:\d+)\/stage/,
    },
    gracefulShutdown: { signal: 'SIGTERM', timeout: 2000 },
    timeout: 30_000,
  },
});
