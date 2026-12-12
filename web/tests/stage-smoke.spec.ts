import { expect, test } from '@playwright/test';

test('stage renders WebGL2 canvas, QR code, audio unlock, and live WebSocket state', async ({
  page,
}) => {
  const errors: string[] = [];
  page.on('pageerror', (err) => errors.push(`pageerror: ${err.message}`));
  page.on('console', (msg) => {
    if (msg.type() === 'error') {
      errors.push(`console.error: ${msg.text()}`);
    }
  });

  await page.goto('/stage');

  const overlay = page.getByTestId('audio-unlock-overlay');
  await expect(overlay).toBeVisible();
  await overlay.click();
  await expect(overlay).toBeHidden();

  await expect(page.getByTestId('ws-status')).toHaveText('Live');
  await expect(page.getByTestId('stage-count')).toHaveText('0/10 on Stage');

  const qrBox = page.getByTestId('stage-qr');
  await expect(qrBox).toBeVisible();
  await expect(page.getByTestId('stage-qr-url')).toContainText(':18080/join');
  const qrLoaded = await qrBox.locator('img').evaluate((img) => {
    const el = img as HTMLImageElement;
    return el.complete && el.naturalWidth > 0;
  });
  expect(qrLoaded).toBe(true);

  const canvas = page.getByTestId('stage-canvas');
  await expect(canvas).toBeVisible();
  const hasWebGl = await canvas.evaluate((el) => {
    const c = el as HTMLCanvasElement;
    return c.width > 0 && c.height > 0 && Boolean(c.getContext('webgl2') || c.getContext('webgl'));
  });
  expect(hasWebGl).toBe(true);

  await page.goto('/join');
  await expect(page.getByRole('heading', { name: 'Join Birthday Bash' })).toBeVisible();

  await page.goto('/host');
  await expect(page.getByRole('heading', { name: 'Host Director Console' })).toBeVisible();

  expect(errors).toEqual([]);
});
