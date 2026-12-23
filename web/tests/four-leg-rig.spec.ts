import { expect, test } from './fixtures/stage.mjs';

test('a Four-Leg Character steps in all three Show Modes', async ({
  context,
  stage: { url: server },
}) => {
  test.setTimeout(60_000);
  const player = await context.newPage();
  const host = await context.newPage();
  const stage = await context.newPage();
  const references = [
    ['dog', 'Dog'],
    ['giraffe', 'Giraffe'],
    ['dog-mirrored', 'Mirrored Dog'],
  ];
  await player.goto(`${server}/join`);
  for (const [index, [drawing, name]] of references.entries()) {
    await player
      .getByLabel('Take or choose a picture')
      .setInputFiles(`../tests/fixtures/animal-rig/${drawing}.png`);
    await player.getByRole('button', { name: 'Preview Drawing' }).click();
    const rig = player.getByLabel('Rig type', { exact: true });
    await expect(rig).toBeVisible();
    if (index > 0) {
      await expect(rig.locator('option[value=four_leg]')).toBeDisabled();
      await player.getByRole('radio', { name: 'Create New Character' }).check();
    }
    await expect(rig.locator('option[value=four_leg]')).toHaveText('Four legs');
    const revised = player.waitForResponse(
      (response) =>
        response.request().method() === 'POST' &&
        /\/api\/previews\/[^/]+$/.test(response.url()) &&
        response.request().postDataJSON().rig_type === 'four_leg',
    );
    await rig.selectOption('four_leg');
    const result = await revised;
    expect(result.ok()).toBe(true);
    expect((await result.json()).uncertain_joints).toEqual([]);
    const send = player.getByRole('button', { name: 'Send to Stage' });
    await expect(send).toBeEnabled();
    await player.getByLabel('Character name').fill(name);
    const saved = player.waitForResponse('**/commit');
    await send.click();
    const response = await saved;
    expect(response.ok()).toBe(true);
    expect((await response.json()).rig_type).toBe('four_leg');
  }

  await host.goto(`${server}/host`);
  await stage.goto(`${server}/stage`);
  await stage
    .getByRole('button', { name: 'Start Stage & Audio', exact: true })
    .click();
  await expect(stage.getByText('Dog', { exact: true })).toBeVisible();
  const canvas = stage.getByTestId('stage-canvas');
  const readShape = (center: number) =>
    canvas.evaluate(
      (el: HTMLCanvasElement, center) =>
        new Promise<number[]>((resolve) => {
          requestAnimationFrame(() => {
            const gl = el.getContext('webgl2');
            if (!gl) throw new Error('WebGL2 is unavailable');
            const width = Math.floor(gl.drawingBufferWidth / 5);
            const left = Math.round(gl.drawingBufferWidth * center - width / 2);
            const height = gl.drawingBufferHeight;
            const pixels = new Uint8Array(width * height * 4);
            gl.readPixels(
              left,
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
      center,
    );
  const mode = host.getByRole('combobox', { name: 'Show Mode', exact: true });
  const play = host.getByRole('button', { name: 'Play', exact: true });
  const pause = host.getByRole('button', { name: 'Pause', exact: true });
  for (const [show, cue] of [
    ['dance_party', stage.locator('.stage-lights')],
    ['birthday_bash', stage.getByTestId('birthday-confetti')],
    ['rhyme_theater', stage.getByTestId('stage-spotlight')],
  ] as const) {
    await mode.selectOption(show);
    await play.click();
    await expect(cue).toBeVisible();
    for (const [, name] of references) {
      const label = stage.getByText(name, { exact: true });
      await expect(label).toBeVisible();
      const center = await label.evaluate(
        (el: HTMLElement) => Number.parseFloat(el.style.left) / 100,
      );
      const first = await readShape(center);
      const area = first.reduce((sum, height) => sum + height, 0);
      expect(area).toBeGreaterThan(0);
      // A vertical bounce keeps the sum in each column the same.
      await expect
        .poll(async () => {
          const current = await readShape(center);
          expect(current.some((height) => height > 0)).toBe(true);
          return (
            current.reduce(
              (difference, height, x) =>
                difference + Math.abs(height - first[x]),
              0,
            ) / area
          );
        })
        .toBeGreaterThan(0.03);
    }
    await pause.click();
  }
});
