import type { RoomState } from '../src/types';
import { expect, test } from './fixtures/stage.mjs';

test('a Player can preview and send a Character in mobile WebKit', async ({
  page,
}) => {
  await page.goto('/join');
  const room = async (): Promise<RoomState> =>
    (await page.request.get('/api/room')).json();
  const before = (await room()).characters;
  await page
    .getByLabel('Take or choose a picture')
    .setInputFiles('tests/fixtures/sensitivity.png');
  await page.getByRole('button', { name: 'Preview Drawing' }).tap();
  const preview = page.getByLabel('Drawing preview', { exact: true });
  await expect(preview).toBeVisible();
  await expect(preview).toHaveAttribute('width', '42');
  expect((await room()).characters).toEqual(before);

  await page.getByLabel('Character name').fill('Safari Figure');
  await page.getByRole('button', { name: 'Send to Stage' }).tap();
  await expect(page.getByRole('status')).toHaveText(
    'Safari Figure is on Stage.',
  );
  expect((await room()).characters).toEqual(
    expect.arrayContaining([
      ...before,
      expect.objectContaining({ name: 'Safari Figure' }),
    ]),
  );
});
