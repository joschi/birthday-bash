import { expect, test } from './fixtures/stage.mjs';

test.use({
  stagePoseModel: true,
  viewport: { width: 960, height: 720 },
  deviceScaleFactor: 1,
});

const loopFrames = 128;
const loopSeconds = (16 * 60) / 87;

test('a stick figure stays connected through Dance Party', async ({
  context,
  page: stage,
  stage: { url, writeFrames },
}) => {
  test.setTimeout(60_000);
  const player = await context.newPage();
  await player.goto(`${url}/join`);
  await player
    .getByLabel('Take or choose a picture')
    .setInputFiles(
      '../.scratch/birthday-bash/evidence/stick-figure-dance/drawing.jpg',
    );
  await player.getByRole('button', { name: 'Preview Drawing' }).click();
  await player.getByLabel('Character name').fill('Stick');
  const commit = player.waitForResponse('**/commit');
  await player.getByRole('button', { name: 'Send to Stage' }).click();
  expect(await (await commit).json()).toMatchObject({ rig_type: 'humanoid' });

  await stage.addInitScript(() => {
    // Set the playback phase directly so each run checks the same poses.
    Object.defineProperty(BaseAudioContext.prototype, 'currentTime', {
      get: () => Number(document.documentElement.dataset.audioTime ?? 0),
    });
    AnalyserNode.prototype.getFloatTimeDomainData = (values) => {
      values.fill(0);
    };
    const { start } = AudioBufferSourceNode.prototype;
    AudioBufferSourceNode.prototype.start = function (when, offset, duration) {
      start.call(this, when, offset, duration);
      document.documentElement.dataset.audioOffset = String(offset ?? 0);
    };
  });
  await stage.goto(`${url}/stage`);
  await stage
    .getByRole('button', { name: 'Start Stage & Audio', exact: true })
    .click();
  await expect(stage.getByText('Stick', { exact: true })).toBeVisible();
  const host = await context.newPage();
  await host.goto(`${url}/host`);
  const dance = stage.waitForResponse('**/assets/motion/dance.bvh');
  await host.getByRole('button', { name: 'Play', exact: true }).click();
  expect(await (await dance).finished()).toBeNull();
  await expect(stage.locator('html')).toHaveAttribute(
    'data-audio-offset',
    /.+/,
  );

  const sampling = { loopFrames, loopSeconds, capture: Boolean(writeFrames) };
  const { frames, recording } = await stage
    .getByTestId('stage-canvas')
    .evaluate(async (canvas: HTMLCanvasElement, sampling) => {
      const { loopFrames, loopSeconds, capture } = sampling;
      const gl = canvas.getContext('webgl2');
      if (!gl) throw new Error('WebGL2 is unavailable');
      const offset = Number(document.documentElement.dataset.audioOffset);
      // Use the Character position to select the same area in each formation.
      const label = document.querySelector<HTMLElement>('.stage-nameplate');
      if (!label) throw new Error('The Character has no nameplate');
      const stageWidth = gl.drawingBufferWidth;
      const width = Math.ceil(stageWidth * 0.25);
      const height = gl.drawingBufferHeight;
      const center = (Number.parseFloat(label.style.left) / 100) * stageWidth;
      const left = Math.max(
        0,
        Math.min(stageWidth - width, Math.round(center - width / 2)),
      );
      const foot = (1 - Number.parseFloat(label.style.top) / 100) * height;
      const rgba = new Uint8Array(width * height * 4);
      const samples = [];
      const recording = [];
      const crop = document.createElement('canvas');
      crop.width = 120;
      crop.height = 200;
      const output = capture ? crop.getContext('2d') : null;
      if (capture && !output) throw new Error('Canvas 2D is unavailable');
      const pixels = output?.createImageData(crop.width, crop.height);
      for (let frame = 0; frame <= loopFrames + 4; frame++) {
        const seconds = (frame / loopFrames) * loopSeconds;
        document.documentElement.dataset.audioTime = String(seconds - offset);
        await new Promise<void>((resolve) =>
          requestAnimationFrame(() => {
            gl.readPixels(
              left,
              0,
              width,
              height,
              gl.RGBA,
              gl.UNSIGNED_BYTE,
              rgba,
            );
            resolve();
          }),
        );
        if (output && pixels) {
          const cropLeft = Math.round(center - left - crop.width / 2);
          const cropBottom = Math.round(foot) - 18;
          for (let row = 0; row < crop.height; row++) {
            const start =
              ((cropBottom + crop.height - 1 - row) * width + cropLeft) * 4;
            pixels.data.set(
              rgba.subarray(start, start + crop.width * 4),
              row * crop.width * 4,
            );
          }
          output.putImageData(pixels, 0, 0);
          output.globalCompositeOperation = 'destination-over';
          output.fillStyle = '#2c224b';
          output.fillRect(0, 0, crop.width, crop.height);
          recording.push(crop.toDataURL());
          continue;
        }
        const ink = new Set<number>();
        let bottom = height;
        let top = -1;
        for (let offset = 3; offset < rgba.length; offset += 4) {
          if (rgba[offset] < 128) continue;
          const pixel = (offset - 3) / 4;
          ink.add(pixel);
          const row = Math.floor(pixel / width);
          bottom = Math.min(bottom, row);
          top = Math.max(top, row);
        }
        const spans = [new Set<number>(), new Set<number>()];
        let faceArea = 0;
        for (const pixel of ink) {
          const x = pixel % width;
          const fraction = (top - Math.floor(pixel / width)) / (top - bottom);
          if (
            fraction < 0.45 &&
            Math.min(...rgba.subarray(pixel * 4, pixel * 4 + 3)) > 190
          )
            faceArea++;
          if (fraction >= 0.24) spans[Number(fraction >= 0.65)].add(x);
        }
        const parts = [];
        for (const first of ink) {
          const pending = [first];
          ink.delete(first);
          let area = 0;
          for (let cursor = 0; cursor < pending.length; cursor++) {
            const pixel = pending[cursor];
            const x = pixel % width;
            const y = Math.floor(pixel / width);
            area++;
            for (
              let row = Math.max(0, y - 1);
              row <= Math.min(height - 1, y + 1);
              row++
            ) {
              for (
                let column = Math.max(0, x - 1);
                column <= Math.min(width - 1, x + 1);
                column++
              ) {
                const next = row * width + column;
                if (ink.delete(next)) pending.push(next);
              }
            }
          }
          if (area >= 20) parts.push(area);
        }
        const [armSpan, legSpan] = spans.map(
          (columns) => Math.max(...columns) - Math.min(...columns),
        );
        samples.push({ frame, parts, armSpan, legSpan, faceArea });
      }
      return { frames: samples, recording };
    }, sampling);
  if (writeFrames) {
    await writeFrames(recording, loopFrames / loopSeconds);
    return;
  }
  expect(
    frames.filter(({ parts }) => parts.length !== 1),
    'Connected silhouette',
  ).toEqual([]);
  expect(frames[0].faceArea).toBeGreaterThan(300);
  for (const { faceArea } of frames) {
    expect(Math.abs(faceArea / frames[0].faceArea - 1)).toBeLessThan(0.1);
  }
  for (const limb of ['armSpan', 'legSpan'] as const) {
    const spans = frames.map((frame) => frame[limb]);
    expect(Math.max(...spans) - Math.min(...spans)).toBeGreaterThan(8);
    expect(Math.abs(spans[0] - spans[loopFrames])).toBeLessThan(3);
  }
});
