import { expect, test } from '@playwright/test';

test('a Four-Leg Character steps in all three Show Modes', async ({
  context,
}) => {
  test.setTimeout(60_000);
  const { process } = globalThis as typeof globalThis & {
    process: { env: Record<string, string | undefined> };
  };
  const server = process.env.BIRTHDAY_BASH_SHOW_URL;
  if (!server) throw new Error('Test server is unavailable');
  const player = await context.newPage();
  const host = await context.newPage();
  const stage = await context.newPage();
  await stage.addInitScript(() => {
    const source = AudioBufferSourceNode.prototype;
    const { start } = source;
    let starts = 0;
    source.start = function (...args) {
      start.apply(this, args);
      document.documentElement.dataset.audioStarts = String(++starts);
    };
  });
  await player.goto(`${server}/join`);
  await player
    .locator('input[name=drawing]')
    .setInputFiles('../tests/fixtures/animal-rig/dog.png');
  await player.getByRole('button', { name: 'Preview Drawing' }).click();
  const rig = player.getByLabel('Rig type');
  await expect(rig.locator('option[value=four_leg]')).toHaveText('Four legs');
  await rig.selectOption('four_leg');
  await expect(rig).toHaveValue('four_leg');
  const send = player.getByRole('button', { name: 'Send to Stage' });
  await expect(send).toBeEnabled();
  await player.getByLabel('Character name').fill('Dog');
  const saved = player.waitForResponse('**/commit');
  await send.click();
  const response = await saved;
  expect(response.ok()).toBe(true);
  expect((await response.json()).rig_type).toBe('four_leg');

  await host.goto(`${server}/host`);
  await stage.goto(`${server}/stage`);
  await stage
    .getByRole('button', { name: 'Start Stage & Audio', exact: true })
    .click();
  await expect(stage.getByText('Dog', { exact: true })).toBeVisible();
  const canvas = stage.getByTestId('stage-canvas');
  const readShape = () =>
    canvas.evaluate(
      (el: HTMLCanvasElement) =>
        new Promise<number[]>((resolve) => {
          requestAnimationFrame(() => {
            const gl = el.getContext('webgl2');
            if (!gl) throw new Error('WebGL2 is unavailable');
            const { drawingBufferWidth: width, drawingBufferHeight: height } =
              gl;
            const pixels = new Uint8Array(width * height * 4);
            gl.readPixels(
              0,
              0,
              width,
              height,
              gl.RGBA,
              gl.UNSIGNED_BYTE,
              pixels,
            );
            const columns: number[] = Array(width).fill(0);
            for (let index = 0; index < width * height; index++) {
              if (pixels[index * 4 + 3] >= 240) columns[index % width]++;
            }
            resolve(columns);
          });
        }),
    );
  const mode = host.getByLabel('Show Mode', { exact: true });
  const play = host.getByRole('button', { name: 'Play', exact: true });
  const pause = host.getByRole('button', { name: 'Pause', exact: true });
  for (const [index, show] of [
    'dance_party',
    'birthday_bash',
    'rhyme_theater',
  ].entries()) {
    await mode.selectOption(show);
    await play.click();
    await expect(stage.locator('html')).toHaveAttribute(
      'data-audio-starts',
      String(index + 1),
    );
    const first = await readShape();
    const area = first.reduce((sum, height) => sum + height, 0);
    expect(area).toBeGreaterThan(0);
    // A vertical bounce keeps the sum in each column the same.
    await expect
      .poll(async () => {
        const current = await readShape();
        expect(current.some((height) => height > 0)).toBe(true);
        return (
          current.reduce(
            (difference, height, x) => difference + Math.abs(height - first[x]),
            0,
          ) / area
        );
      })
      .toBeGreaterThan(0.03);
    await pause.click();
  }
});
