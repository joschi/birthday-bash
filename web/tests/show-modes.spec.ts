import { expect, test } from './fixtures/stage.mjs';

test('the Host directs three Show Modes on a live Stage', async ({
  page: host,
  context,
  stage: { url: server },
}) => {
  test.setTimeout(60_000);

  const stage = await context.newPage();
  const player = await context.newPage();
  const errors: string[] = [];
  stage.on('pageerror', (error) => errors.push(error.message));
  stage.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });
  await stage.addInitScript(() => {
    const source = AudioBufferSourceNode.prototype;
    const { start, stop } = source;
    let starts = 0;
    let stops = 0;
    source.start = function (...args) {
      start.apply(this, args);
      document.documentElement.dataset.audioStarts = String(++starts);
    };
    source.stop = function (...args) {
      stop.apply(this, args);
      document.documentElement.dataset.audioStops = String(++stops);
    };
    const animationFrame = window.requestAnimationFrame.bind(window);
    window.requestAnimationFrame = (callback) =>
      animationFrame(() =>
        callback(Number(document.documentElement.dataset.frameTime ?? 0)),
      );
  });

  await host.goto(`${server}/host`);
  await stage.goto(`${server}/stage`);
  await stage
    .getByRole('button', { name: 'Start Stage & Audio', exact: true })
    .click();
  await player.goto(`${server}/join`);
  await player
    .getByLabel('Take or choose a picture')
    .setInputFiles('../tests/fixtures/pose/non-humanoid.png');
  await player.getByRole('button', { name: 'Preview Drawing' }).click();
  await player.getByLabel('Rig type', { exact: true }).selectOption('humanoid');
  await player.getByLabel('Character name').fill('Dancer');
  const lobbyMotion = Promise.all([
    stage.waitForResponse('**/assets/motion/idle.bvh'),
    stage.waitForResponse('**/assets/motion/wave.bvh'),
  ]);
  const upload = player.waitForResponse('**/commit', { timeout: 10_000 });
  await player.getByRole('button', { name: 'Send to Stage' }).click();
  expect((await (await upload).json()).rig_type).toBe('humanoid');
  const clips = await lobbyMotion;
  expect(clips.every((response) => response.ok())).toBe(true);
  await Promise.all(clips.map((clip) => clip.finished()));
  await expect(stage.getByText('Dancer', { exact: true })).toBeVisible();

  const canvas = stage.getByTestId('stage-canvas');
  const pose = (crop = [0, 1]) =>
    canvas.evaluate(
      (el: HTMLCanvasElement, [from, to]) =>
        new Promise<{
          hash: number;
          width: number;
          top: number;
          profile: number[];
        }>((resolve) => {
          requestAnimationFrame(() => {
            const gl = el.getContext('webgl2');
            if (!gl) throw new Error('WebGL2 is unavailable');
            const { drawingBufferWidth: width, drawingBufferHeight: height } =
              gl;
            const start = Math.floor(width * from);
            const columns = Math.ceil(width * to) - start;
            const pixels = new Uint8Array(columns * height * 4);
            gl.readPixels(
              start,
              0,
              columns,
              height,
              gl.RGBA,
              gl.UNSIGNED_BYTE,
              pixels,
            );
            if (gl.getError() !== gl.NO_ERROR)
              throw new Error('Stage WebGL error');
            let hash = 0;
            let left = width;
            let right = -1;
            let top = 0;
            const profile: number[] = Array(columns).fill(0);
            for (let pixel = 0; pixel < columns * height; pixel++) {
              const alpha = pixels[pixel * 4 + 3];
              hash = (Math.imul(hash, 31) + alpha) | 0;
              if (alpha >= 240) {
                const x = pixel % columns;
                top = Math.floor(pixel / columns);
                profile[x]++;
                left = Math.min(left, x);
                right = Math.max(right, x);
              }
            }
            resolve({
              hash,
              width: Math.max(0, right - left + 1),
              top: top / height,
              profile,
            });
          });
        }),
      crop,
    );
  const audio = stage.locator('html');
  const play = host.getByRole('button', { name: 'Play', exact: true });
  const pause = host.getByRole('button', { name: 'Pause', exact: true });
  const dancerPose = () => pose([0.38, 0.62]);
  await stage.evaluate(() => {
    document.documentElement.dataset.frameTime = String(
      performance.now() + 1000,
    );
  });
  const idle = await dancerPose();

  expect(idle.width).toBeGreaterThan(0);
  const dance = stage.waitForResponse('**/assets/motion/dance.bvh');
  await play.click();
  const danceClip = await dance;
  expect(danceClip.ok()).toBe(true);
  expect(await danceClip.finished()).toBeNull();
  await expect(audio).toHaveAttribute('data-audio-starts', '1');
  await expect(stage.locator('.stage-lights')).toBeVisible();
  // Sum each column to measure shape changes during vertical beat bounce.
  const idleArea = idle.profile.reduce((sum, height) => sum + height, 0);
  await expect
    .poll(
      async () => {
        const current = await dancerPose();
        expect(current.width).toBeGreaterThan(0);
        return (
          current.profile.reduce(
            (difference, height, x) =>
              difference + Math.abs(height - idle.profile[x]),
            0,
          ) / idleArea
        );
      },
      { timeout: 8500 },
    )
    .toBeGreaterThan(0.03);
  const lateStage = await context.newPage();
  const lateTrack = lateStage.waitForResponse('**/assets/music/dance.ogg');
  await lateStage.goto(`${server}/stage`);
  await lateStage
    .getByRole('button', { name: 'Start Stage & Audio', exact: true })
    .click();
  expect((await lateTrack).ok()).toBe(true);
  await lateStage.close();
  await pause.click();
  await expect(audio).toHaveAttribute('data-audio-stops', '1');
  await expect.poll(dancerPose).toEqual(idle);

  const mode = host.getByRole('combobox', { name: 'Show Mode', exact: true });
  await mode.selectOption('birthday_bash');
  await host.getByLabel('Birthday Name').fill('Ari');
  await host.getByLabel('Birthday age').fill('8');
  await host.getByRole('button', { name: 'Save birthday' }).click();
  await expect(
    stage.getByRole('heading', { name: 'Happy Birthday, Ari!' }),
  ).toBeVisible();
  await expect(stage.getByText('Age 8')).toBeVisible();
  await expect(
    stage.getByRole('img', { name: 'Birthday cake with candles' }),
  ).toBeVisible();
  await host.reload();
  await expect(host.getByLabel('Birthday Name')).toHaveValue('Ari');
  await expect(host.getByLabel('Birthday age')).toHaveValue('8');
  await play.click();
  await expect(audio).toHaveAttribute('data-audio-starts', '2');
  await expect(stage.getByTestId('birthday-confetti')).toBeVisible();
  expect((await pose()).width).toBeGreaterThan(0);

  const uploadStars = (from: number, to: number) =>
    player.evaluate(
      async ([from, to]) => {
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
        const slots = [];
        for (let index = from; index <= to; index++) {
          const body = new FormData();
          body.append('name', `Star ${index}`);
          body.append('drawing', drawing, 'drawing.png');
          const response = await fetch('/api/characters', {
            method: 'POST',
            body,
          });
          if (!response.ok) throw new Error(await response.text());
          slots.push((await response.json()).slot);
        }
        return slots;
      },
      [from, to],
    );
  expect(await uploadStars(2, 3)).toEqual([1, 2]);
  await host
    .getByRole('region', { name: 'Stage', exact: true })
    .getByRole('listitem')
    .filter({ hasText: 'Dancer' })
    .getByRole('button', { name: 'Send Backstage' })
    .click();
  await expect(stage.getByTestId('stage-count')).toHaveText('2/10 on Stage');
  await stage.evaluate(() => {
    document.documentElement.dataset.frameTime = String(
      performance.now() + 1000,
    );
  });
  await expect(stage.getByText('Dancer', { exact: true })).toHaveCount(0);

  await pause.click();
  await mode.selectOption('rhyme_theater');
  await host
    .getByRole('combobox', { name: 'Track', exact: true })
    .selectOption('twinkle_slow');
  const rhyme = stage.waitForResponse('**/assets/music/twinkle-slow.ogg');
  await play.click();
  expect((await rhyme).ok()).toBe(true);
  await expect(audio).toHaveAttribute('data-audio-starts', '3');
  await expect(stage.getByText('Twinkle, twinkle, little star')).toBeVisible();
  await expect(stage.getByTestId('stage-spotlight')).toBeVisible();
  await expect(stage.getByTestId('theater-curtains')).toBeVisible();
  await host
    .getByRole('combobox', { name: 'Backdrop', exact: true })
    .selectOption('dance_party');
  await expect(stage.getByTestId('stage-backdrop')).toHaveAttribute(
    'src',
    '/assets/backdrops/dance.svg',
  );

  const spotlight = stage.getByTestId('stage-spotlight');
  const star = (name: string) => stage.getByText(name, { exact: true });
  const spotlightIsOn = async (name: string) => {
    await expect
      .poll(async () => {
        const [left, target] = await Promise.all(
          [spotlight, star(name)].map((item) =>
            item.evaluate((el: HTMLElement) =>
              Number.parseFloat(el.style.left),
            ),
          ),
        );
        return Math.abs(left - target);
      })
      .toBeLessThan(0.1);
  };
  await spotlightIsOn('Star 2');
  await expect(stage.getByText('How I wonder what you are')).toBeVisible({
    timeout: 8500,
  });
  await spotlightIsOn('Star 3');

  await host
    .getByRole('region', { name: 'Backstage' })
    .getByRole('listitem')
    .filter({ hasText: 'Dancer' })
    .getByRole('button', { name: 'Bring on Stage' })
    .click();
  expect(await uploadStars(4, 10)).toEqual([3, 4, 5, 6, 7, 8, 9]);
  await expect(star('Star 4')).toBeVisible();
  await expect(star('Star 10')).toBeVisible();
  await expect(stage.getByTestId('stage-count')).toHaveText('10/10 on Stage');

  await stage.evaluate(() => {
    document.documentElement.dataset.frameTime = String(
      performance.now() + 1000,
    );
  });
  await expect(stage.getByText('Up above the world so high')).toBeVisible({
    timeout: 8500,
  });
  await spotlightIsOn('Dancer');
  const sendBackstage = (name: string) =>
    host
      .getByRole('region', { name: 'Stage', exact: true })
      .getByRole('listitem')
      .filter({ has: host.getByText(name, { exact: true }) })
      .getByRole('button', { name: 'Send Backstage' })
      .click();
  await sendBackstage('Star 2');
  await expect(stage.getByTestId('stage-count')).toHaveText('9/10 on Stage');
  await sendBackstage('Dancer');
  await expect(stage.getByTestId('stage-count')).toHaveText('8/10 on Stage');
  await stage.evaluate(() => {
    document.documentElement.dataset.frameTime = String(
      performance.now() + 1000,
    );
  });
  await spotlightIsOn('Star 4');
  await expect(audio).toHaveAttribute('data-audio-starts', '3');
  await expect(audio).toHaveAttribute('data-audio-stops', '2');
  expect((await pose()).width).toBeGreaterThan(0);

  await mode.selectOption('dance_party');
  await expect(audio).toHaveAttribute('data-audio-starts', '4');
  expect((await pose()).width).toBeGreaterThan(0);
  await mode.selectOption('birthday_bash');
  await expect(audio).toHaveAttribute('data-audio-starts', '5');
  await expect(stage.getByTestId('birthday-confetti')).toBeVisible();
  expect((await pose()).width).toBeGreaterThan(0);
  expect(errors).toEqual([]);
});
