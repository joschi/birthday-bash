import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests',
  timeout: 30_000,
  use: {
    baseURL: 'http://127.0.0.1:18080',
    launchOptions: {
      args: ['--use-gl=angle', '--use-angle=swiftshader'],
    },
  },
  webServer: {
    command:
      'rm -rf /tmp/birthday-bash-e2e && ../target/debug/birthday-bash --port 18080 --no-pin --data-dir /tmp/birthday-bash-e2e',
    url: 'http://127.0.0.1:18080/api/room',
    reuseExistingServer: false,
    timeout: 30_000,
  },
});
