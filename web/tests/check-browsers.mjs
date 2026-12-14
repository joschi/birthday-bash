import { chromium, webkit } from '@playwright/test';

for (const browserType of [chromium, webkit]) {
  const name = browserType.name();
  try {
    const browser = await browserType.launch();
    await browser.close();
    process.stdout.write(`${name} is ready.\n`);
  } catch (error) {
    process.exitCode = 1;
    process.stderr.write(`Could not launch ${name}.\n${error}\n`);
  }
}

if (process.exitCode) {
  process.stderr.write(
    'If a browser is missing, run npm --prefix web run install:browsers.\n',
  );
}
