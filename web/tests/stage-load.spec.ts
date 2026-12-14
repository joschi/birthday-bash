import { expect, test } from '@playwright/test';

const env = (
  globalThis as typeof globalThis & {
    process: { env: Record<string, string | undefined> };
  }
).process.env;

const measureFrameRate = env.BIRTHDAY_BASH_CHROME_PERF === '1';
test.use({
  viewport: measureFrameRate
    ? { width: 1920, height: 1080 }
    : { width: 960, height: 540 },
});

test('ten Characters animate across every active Show Mode', async ({
  page: stage,
  context,
  request,
}) => {
  test.setTimeout(90_000);
  const server = env.BIRTHDAY_BASH_LOAD_URL;
  if (!server) throw new Error('Stage load test server did not start');
  const errors: string[] = [];
  stage.on('pageerror', (error) => errors.push(error.message));
  stage.on('console', (message) => {
    if (
      message.type() === 'error' ||
      (message.type() === 'warning' &&
        /BVH|Could not load.+motion/.test(message.text()))
    ) {
      errors.push(`${message.text()} ${message.location().url}`.trim());
    }
  });
  await stage.addInitScript(() => {
    document.addEventListener(
      'webglcontextlost',
      () => console.error('Stage lost its WebGL context'),
      { capture: true },
    );
  });

  const host = await context.newPage();
  await host.goto(`${server}/host`);
  await stage.goto(`${server}/join`);
  const drawing = stage.getByLabel('Take or choose a picture');
  await drawing.setInputFiles('../tests/fixtures/pose/non-humanoid.png');
  for (let index = 0; index < 10; index++) {
    const rigType = index % 2 === 0 ? 'humanoid' : 'wobble';
    const preview = await drawing.evaluate(async (input: HTMLInputElement) => {
      const file = input.files?.[0];
      if (!file) throw new Error('Drawing fixture is missing');
      const body = new FormData();
      body.append('drawing', file);
      const response = await fetch('/api/previews', { method: 'POST', body });
      if (!response.ok) throw new Error(await response.text());
      return response.json();
    });
    const { id } = preview;
    let { revision } = preview;
    if (rigType === 'humanoid') {
      const changed = await request.post(`${server}/api/previews/${id}`, {
        data: { rig_type: rigType },
      });
      expect(changed.ok()).toBe(true);
      ({ revision } = await changed.json());
    }
    const publication = await request.post(
      `${server}/api/previews/${id}/commit`,
      {
        data: {
          name: `Player ${index + 1}`,
          revision,
          submission: index.toString(16).padStart(32, '0'),
        },
      },
    );
    expect(publication.status()).toBe(201);
    expect(await publication.json()).toMatchObject({
      slot: index,
      rig_type: rigType,
    });
  }
  const wave = stage.waitForResponse('**/assets/motion/wave.bvh');
  await stage.goto(`${server}/stage`);
  await stage
    .getByRole('button', { name: 'Start Stage & Audio', exact: true })
    .click();
  await expect(stage.getByTestId('stage-count')).toHaveText('10/10 on Stage');
  if (measureFrameRate) {
    const renderer = await stage
      .getByTestId('stage-canvas')
      .evaluate((element: HTMLCanvasElement) => {
        const gl = element.getContext('webgl2');
        const info = gl?.getExtension('WEBGL_debug_renderer_info');
        return info && gl?.getParameter(info.UNMASKED_RENDERER_WEBGL);
      });
    expect(renderer, 'Chrome WebGL2 renderer').toBeTruthy();
    expect(renderer).not.toMatch(/swiftshader|llvmpipe|softpipe|software/i);
    console.log(`WebGL2 renderer: ${renderer}`);
  }
  for (let index = 1; index <= 10; index++) {
    await expect(
      stage.getByText(`Player ${index}`, { exact: true }),
    ).toBeVisible();
  }

  const canvas = stage.getByTestId('stage-canvas');
  const profiles = () =>
    canvas.evaluate(
      (element: HTMLCanvasElement) =>
        new Promise<number[][]>((resolve, reject) => {
          requestAnimationFrame(() => {
            const gl = element.getContext('webgl2');
            if (!gl || gl.isContextLost()) {
              reject(new Error('Stage WebGL2 context is unavailable'));
              return;
            }
            const { drawingBufferWidth: width, drawingBufferHeight: height } =
              gl;
            // Measure each Character above its nameplate. Column totals ignore vertical bounce.
            const result = Array.from(
              document.querySelectorAll<HTMLElement>('.stage-nameplate'),
            ).map((label) => {
              const center = Number.parseFloat(label.style.left) / 100;
              const foot = 1 - Number.parseFloat(label.style.top) / 100;
              const left = Math.max(0, Math.floor((center - 0.075) * width));
              const right = Math.min(
                width,
                Math.ceil((center + 0.075) * width),
              );
              const bottom = Math.floor(foot * height);
              const rows = Math.floor(0.21 * height);
              const columns = right - left;
              const rgba = new Uint8Array(columns * rows * 4);
              gl.readPixels(
                left,
                bottom,
                columns,
                rows,
                gl.RGBA,
                gl.UNSIGNED_BYTE,
                rgba,
              );
              const totals = Array<number>(columns).fill(0);
              for (let pixel = 0; pixel < columns * rows; pixel++) {
                if (rgba[pixel * 4 + 3] >= 240) totals[pixel % columns]++;
              }
              return totals;
            });
            if (gl.getError() !== gl.NO_ERROR)
              reject(new Error('Stage WebGL error'));
            else resolve(result);
          });
        }),
    );

  const modes = [
    ['dance_party', 'dance', 'dance', 'dance', stage.locator('.stage-lights')],
    [
      'birthday_bash',
      'happy-birthday',
      'birthday',
      'cheer',
      stage.getByTestId('birthday-confetti'),
    ],
    [
      'rhyme_theater',
      'twinkle',
      'rhyme',
      'wave',
      stage.getByText('Twinkle, twinkle, little star', { exact: true }),
    ],
  ] as const;
  for (const [mode, track, backdrop, clip, cue] of modes) {
    await test.step(mode, async () => {
      await host
        .getByRole('combobox', { name: 'Show Mode', exact: true })
        .selectOption(mode);
      const audio = stage.waitForResponse(`**/assets/music/${track}.ogg`);
      const motion =
        clip === 'wave'
          ? wave
          : stage.waitForResponse(`**/assets/motion/${clip}.bvh`);
      await host.getByRole('button', { name: 'Play', exact: true }).click();
      expect((await audio).ok()).toBe(true);
      await expect(stage.getByTestId('stage-backdrop')).toHaveAttribute(
        'src',
        `/assets/backdrops/${backdrop}.svg`,
      );
      await stage.bringToFront();
      const motionResponse = await motion;
      expect(motionResponse.ok()).toBe(true);
      expect(await motionResponse.finished()).toBeNull();
      await expect(cue).toBeVisible();

      const baseline = await profiles();
      expect(baseline).toHaveLength(10);
      const area = (profile: number[]) =>
        profile.reduce((sum, count) => sum + count, 0);
      expect(Math.min(...baseline.map(area))).toBeGreaterThan(50);
      const moving = new Set<number>();
      await expect
        .poll(async () => {
          const current = await profiles();
          expect(current).toHaveLength(10);
          expect(Math.min(...current.map(area))).toBeGreaterThan(50);
          for (const [index, before] of baseline.entries()) {
            if (
              current[index].reduce(
                (change, count, column) =>
                  change + Math.abs(count - before[column]),
                0,
              ) >
              area(before) * 0.03
            ) {
              moving.add(index);
            }
          }
          return moving.size;
        })
        .toBe(10);

      if (measureFrameRate) {
        const intervals = await stage.evaluate(
          () =>
            new Promise<number[]>((resolve) => {
              const delays: number[] = [];
              requestAnimationFrame((start) => {
                let last = start;
                const sample = (now: number) => {
                  delays.push(now - last);
                  last = now;
                  if (now - start < 5000) requestAnimationFrame(sample);
                  else resolve(delays);
                };
                requestAnimationFrame(sample);
              });
            }),
        );
        const fps =
          (1000 * intervals.length) /
          intervals.reduce((sum, delay) => sum + delay, 0);
        const p95 = intervals.sort((a, b) => a - b)[
          Math.ceil(intervals.length * 0.95) - 1
        ];
        console.log(
          `${mode}: ${fps.toFixed(1)} fps, p95 frame interval ${p95.toFixed(1)} ms`,
        );
        expect(fps).toBeGreaterThanOrEqual(59);
        expect(p95).toBeLessThanOrEqual(25);
      }
      await host.getByRole('button', { name: 'Pause', exact: true }).click();
    });
  }
  expect(errors).toEqual([]);
});
