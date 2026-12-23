import { expect, test } from './fixtures/stage.mjs';

test('Winged Rigs move wings and flippers on the ground in each Show Mode', async ({
  page: host,
  context,
  stage: { url: server },
}) => {
  test.setTimeout(60_000);
  const player = await context.newPage();
  const stage = await context.newPage();

  await player.goto(`${server}/join`);
  for (const [fixture, name] of [
    ['penguin', 'Penguin'],
    ['bird', 'Bird'],
  ]) {
    await player
      .getByLabel('Take or choose a picture')
      .setInputFiles(`../tests/fixtures/animal-rig/${fixture}.png`);
    await player.getByRole('button', { name: 'Preview Drawing' }).click();
    const presets = player.getByLabel('Rig type', { exact: true });
    await expect(presets).toBeVisible();
    if (fixture === 'bird') {
      await expect(presets.locator('option[value=winged]')).toBeDisabled();
      await player.getByRole('radio', { name: 'Create New Character' }).check();
    }
    await expect(
      presets.getByRole('option', { name: 'Two legs and two wings' }),
    ).toHaveCount(1);

    const revised = player.waitForResponse(
      (response) =>
        response.request().method() === 'POST' &&
        /\/api\/previews\/[^/]+$/.test(response.url()) &&
        response.request().postDataJSON().rig_type === 'winged',
    );
    await presets.selectOption({ label: 'Two legs and two wings' });
    const result = await revised;
    expect(result.ok()).toBe(true);
    expect((await result.json()).uncertain_joints).toEqual([]);
    await player.getByLabel('Character name').fill(name);
    const published = player.waitForResponse('**/commit');
    await player.getByRole('button', { name: 'Send to Stage' }).click();
    const publication = await published;
    expect(publication.ok()).toBe(true);
    expect((await publication.json()).rig_type).toBe('winged');
  }

  await host.goto(`${server}/host`);
  await stage.goto(`${server}/stage`);
  await stage
    .getByRole('button', { name: 'Start Stage & Audio', exact: true })
    .click();
  const canvas = stage.getByTestId('stage-canvas');
  const shape = (center: number) =>
    canvas.evaluate(
      (el: HTMLCanvasElement, center) =>
        new Promise<{ floor: number; columns: number[] }>((resolve) => {
          requestAnimationFrame(() => {
            const gl = el.getContext('webgl2');
            if (!gl) throw new Error('WebGL2 is unavailable');
            const width = Math.ceil(gl.drawingBufferWidth / 5);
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
            let floor = height;
            for (let i = 0; i < width * height; i++) {
              if (pixels[i * 4 + 3] < 240) continue;
              floor = Math.min(floor, Math.floor(i / width));
              columns[i % width]++;
            }
            resolve({ floor, columns });
          });
        }),
      center,
    );

  const mode = host.getByRole('combobox', { name: 'Show Mode', exact: true });
  const play = host.getByRole('button', { name: 'Play', exact: true });
  const pause = host.getByRole('button', { name: 'Pause', exact: true });
  for (const [name, cue] of [
    ['dance_party', stage.locator('.stage-lights')],
    ['birthday_bash', stage.getByTestId('birthday-confetti')],
    ['rhyme_theater', stage.getByTestId('stage-spotlight')],
  ] as const) {
    await mode.selectOption(name);
    await play.click();
    await expect(cue).toBeVisible();
    for (const name of ['Penguin', 'Bird']) {
      const label = stage.getByText(name, { exact: true });
      await expect(label).toBeVisible();
      const center = await label.evaluate(
        (el: HTMLElement) => Number.parseFloat(el.style.left) / 100,
      );
      const first = await shape(center);
      const area = first.columns.reduce((sum, height) => sum + height, 0);
      expect(area).toBeGreaterThan(0);
      await expect
        .poll(
          async () => {
            const current = await shape(center);
            expect(Math.abs(current.floor - first.floor)).toBeLessThanOrEqual(
              1,
            );
            const change = current.columns.reduce(
              (sum, height, x) => sum + Math.abs(height - first.columns[x]),
              0,
            );
            return change / area;
          },
          { timeout: 8500 },
        )
        .toBeGreaterThan(0.035);
    }
    await pause.click();
  }
});
