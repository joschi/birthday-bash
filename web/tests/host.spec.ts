import { expect, test as unpinnedTest } from './fixtures/stage.mjs';

const test = unpinnedTest.extend({ stagePin: true });

test('a PIN unlocks the Host Console and Stage controls update a separate tab', async ({
  page,
  context,
  stage: pinnedStage,
}) => {
  const { url: server, pin } = pinnedStage;
  if (!pin) throw new Error('The Stage server did not report a PIN');

  await page.goto(`${server}/host`);
  const pinField = page.getByLabel('Host PIN');
  const unlock = page.getByRole('button', { name: 'Unlock' });
  await expect(page.getByRole('heading', { name: 'Backstage' })).toBeHidden();
  await pinField.fill(pin === '0000' ? '0001' : '0000');
  await unlock.click();
  await expect(page.getByRole('status')).toHaveText('Incorrect Host PIN.');
  await pinField.fill(pin);
  await unlock.click();

  const stage = await context.newPage();
  const errors: string[] = [];
  stage.on('pageerror', (error) => errors.push(error.message));
  stage.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });
  await stage.goto(`${server}/stage`);
  await stage
    .getByRole('button', { name: 'Start Stage & Audio', exact: true })
    .click();

  const onStage = page.getByRole('region', { name: 'Stage', exact: true });
  const backstage = page.getByRole('region', {
    name: 'Backstage',
    exact: true,
  });
  await expect(onStage).toBeVisible();

  const uploaded = await page.evaluate(async () => {
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = 120;
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('Canvas 2D is unavailable');
    ctx.fillStyle = 'white';
    ctx.fillRect(0, 0, 120, 120);
    ctx.fillStyle = 'black';
    ctx.fillRect(42, 24, 36, 72);
    const drawing = await new Promise<Blob>((resolve, reject) => {
      canvas.toBlob((blob) =>
        blob ? resolve(blob) : reject(new Error('PNG encoding failed')),
      );
    });
    const results: {
      status: number;
      slot: number | null;
      texture_url: string;
    }[] = [];
    for (let number = 1; number <= 11; number++) {
      const body = new FormData();
      const name = ['Cake 1', 'Cake 1', 'Cake 1 (1)'][number - 1];
      body.append('name', name ?? `Cake ${number}`);
      body.append('drawing', drawing, 'drawing.png');
      const response = await fetch('/api/characters', { method: 'POST', body });
      if (!response.ok) throw new Error(await response.text());
      results.push({ ...(await response.json()), status: response.status });
    }
    return results;
  });
  expect(uploaded.every(({ status }) => status === 201)).toBe(true);
  expect(uploaded[10].slot).toBeNull();
  await expect(stage.getByTestId('stage-count')).toHaveText('10/10 on Stage');
  await expect(onStage.getByText('10 of 10 Characters on Stage')).toBeVisible();
  await expect(onStage.getByText(/^Slot \d+$/)).toHaveCount(0);
  await expect(backstage.getByText('Cake 11', { exact: true })).toBeVisible();
  await expect(stage.getByText('Cake 11', { exact: true })).toHaveCount(0);

  await expect(onStage.getByText('Cake 1 (2)', { exact: true })).toBeVisible();
  await expect(onStage.getByText('Cake 1 (3)', { exact: true })).toBeVisible();
  await backstage
    .getByLabel('Replace on Stage')
    .selectOption({ label: 'Cake 1 (2)' });
  await backstage.getByRole('button', { name: 'Bring on Stage' }).click();
  await expect(backstage.getByRole('listitem').locator('img')).toHaveAttribute(
    'src',
    uploaded[0].texture_url,
  );
  await expect(stage.getByText('Cake 11', { exact: true })).toBeVisible();
  await expect(stage.getByText('Cake 1', { exact: true })).toHaveCount(1);

  const incoming = onStage.getByRole('listitem').filter({ hasText: 'Cake 11' });
  await incoming
    .getByRole('button', { name: 'Spotlight', exact: true })
    .click();
  await expect(stage.getByTestId('stage-spotlight')).toBeVisible();
  await page.getByLabel('Show nameplates').uncheck();
  await page.getByLabel('Show join QR code').uncheck();
  await expect(stage.getByText('Cake 11', { exact: true })).toBeHidden();
  await expect(stage.getByTestId('stage-qr')).toBeHidden();

  await page.getByRole('button', { name: 'Clear Stage' }).click();
  await expect(stage.getByTestId('stage-count')).toHaveText('0/10 on Stage');
  await expect(stage.getByTestId('stage-spotlight')).toBeHidden();
  await expect(backstage.getByRole('listitem')).toHaveCount(11);
  page.once('dialog', (dialog) => dialog.accept());
  await backstage
    .getByRole('listitem')
    .filter({ hasText: 'Cake 11' })
    .getByRole('button', { name: 'Delete' })
    .click();
  await expect(backstage.getByRole('listitem')).toHaveCount(10);
  expect(
    (await page.request.get(server + uploaded[10].texture_url)).status(),
  ).toBe(404);

  await page.reload();
  await expect(backstage.getByRole('listitem')).toHaveCount(10);
  await expect(backstage.getByText('Cake 11', { exact: true })).toHaveCount(0);
  expect(errors).toEqual([]);
});

unpinnedTest(
  'the Host Console opens without a PIN when the PIN gate is disabled',
  async ({ page }) => {
    await page.goto('/host');
    await expect(page.getByRole('region', { name: 'Backstage' })).toBeVisible();
    await expect(page.getByLabel('Host PIN')).toBeHidden();
  },
);
