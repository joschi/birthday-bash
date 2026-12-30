import { devices } from '@playwright/test';
import type { Rig } from '../src/characterDeformer';
import type { DrawingPreview } from '../src/drawingPreview';
import type { Character, RoomState, ServerEvent } from '../src/types';
import { humanoidRig } from './fixtures/humanoid-rig';
import { expect, test } from './fixtures/stage.mjs';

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
  const source = page.getByRole('link', { name: 'Source and license' });
  await expect(overlay).toBeVisible();
  await expect(source).toBeVisible();
  await overlay.click();
  await expect(overlay).toBeHidden();
  await expect(source).toBeHidden();

  await expect(page.getByTestId('ws-status')).toHaveText('Live');
  await expect(page.getByTestId('stage-count')).toHaveText('0/10 on Stage');

  const qrBox = page.getByTestId('stage-qr');
  await expect(qrBox).toBeVisible();
  await expect(page.getByTestId('stage-qr-url')).toContainText(
    `:${new URL(page.url()).port}/join`,
  );
  const qrLoaded = await qrBox.locator('img').evaluate((img) => {
    const el = img as HTMLImageElement;
    return el.complete && el.naturalWidth > 0;
  });
  expect(qrLoaded).toBe(true);

  const canvas = page.getByTestId('stage-canvas');
  await expect(canvas).toBeVisible();
  const hasWebGl2 = await canvas.evaluate((el) => {
    const c = el as HTMLCanvasElement;
    return c.width > 0 && c.height > 0 && Boolean(c.getContext('webgl2'));
  });
  expect(hasWebGl2).toBe(true);

  await page.goto('/join');
  await expect(
    page.getByRole('heading', { name: 'Join Birthday Bash' }),
  ).toBeVisible();
  await source.click();
  await expect(
    page.getByRole('heading', { name: 'Source and license' }),
  ).toBeVisible();
  await expect(
    page.getByRole('link', { name: 'Read the license' }),
  ).toHaveAttribute('href', '/license.txt');

  await page.goto('/host');
  await expect(
    page.getByRole('heading', { name: 'Host Console' }),
  ).toBeVisible();
  await expect(source).toBeVisible();

  expect(errors).toEqual([]);
});

test('a Player can retry a blank Drawing and send a Character to a live Stage', async ({
  page,
  context,
}) => {
  const stage = await context.newPage();
  const errors: string[] = [];
  stage.on('pageerror', (error) => errors.push(error.message));
  stage.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });
  await stage.goto('/stage');
  await stage
    .getByRole('button', { name: 'Start Stage & Audio', exact: true })
    .click();
  await expect(stage.getByTestId('ws-status')).toHaveText('Live');
  const readStage = () =>
    stage.getByTestId('stage-canvas').evaluate(
      (canvas: HTMLCanvasElement) =>
        new Promise<number>((resolve, reject) => {
          requestAnimationFrame(() => {
            const gl = canvas.getContext('webgl2');
            if (!gl) {
              reject(new Error('WebGL2 is unavailable'));
              return;
            }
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
            resolve(pixels.reduce((sum, channel) => sum + channel, 0));
          });
        }),
    );
  const emptyStage = await readStage();

  await page.goto('/join');
  const picker = page.getByLabel('Take or choose a picture');
  const pickDrawing = (blank: boolean) =>
    picker.evaluate(async (input: HTMLInputElement, blank) => {
      const canvas = document.createElement('canvas');
      canvas.width = 1800;
      canvas.height = 900;
      if (!blank) {
        const ctx = canvas.getContext('2d');
        if (!ctx) throw new Error('Canvas 2D is unavailable');
        ctx.lineWidth = 18;
        ctx.beginPath();
        ctx.ellipse(900, 450, 210, 300, 0, 0, 2 * Math.PI);
        ctx.stroke();
      }
      const png = await new Promise<Blob>((resolve, reject) => {
        canvas.toBlob((blob) =>
          blob ? resolve(blob) : reject(new Error('PNG encoding failed')),
        );
      });
      const files = new DataTransfer();
      files.items.add(new File([png], 'drawing.png', { type: 'image/png' }));
      input.files = files.files;
      input.dispatchEvent(new Event('change', { bubbles: true }));
    }, blank);

  await pickDrawing(true);
  await page.getByRole('button', { name: 'Preview Drawing' }).click();
  await expect(page.getByRole('status')).toContainText('Try again');
  await expect(stage.getByTestId('stage-count')).toHaveText('0/10 on Stage');

  await pickDrawing(false);
  await page.getByRole('button', { name: 'Preview Drawing' }).click();
  await page.getByLabel('Character name').fill('Orbit');
  const upload = page.waitForResponse((response) =>
    response.url().endsWith('/commit'),
  );
  const texture = stage.waitForResponse((response) =>
    response.url().endsWith('/cutout.png'),
  );
  await page.getByRole('button', { name: 'Send to Stage' }).click();

  const response = await upload;
  expect(response.status()).toBe(201);
  const character = await response.json();
  const jpeg = await page.evaluate(async (url: string) => {
    const drawing = await (await fetch(url)).blob();
    const bitmap = await createImageBitmap(drawing);
    const canvas = document.createElement('canvas');
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('Canvas 2D is unavailable');
    ctx.drawImage(bitmap, 0, 0);
    const pixel = Array.from(ctx.getImageData(0, 0, 1, 1).data);
    const width = bitmap.width;
    bitmap.close();
    return { type: drawing.type, width, pixel };
  }, character.drawing_url);
  expect(jpeg).toEqual({
    type: 'image/jpeg',
    width: 1600,
    pixel: [255, 255, 255, 255],
  });
  expect((await texture).ok()).toBe(true);
  // The confirmation waits for the server to rebuild the preview.
  await expect(page.getByRole('status')).toContainText('Orbit is on Stage', {
    timeout: 10_000,
  });
  await expect(stage.getByTestId('stage-count')).toHaveText('1/10 on Stage');
  await expect(stage.getByText('Orbit', { exact: true })).toBeVisible();
  await expect.poll(readStage).not.toBe(emptyStage);
  await expect(stage.getByTestId('audio-unlock-overlay')).toBeHidden();

  await stage.reload();
  await stage
    .getByRole('button', { name: 'Start Stage & Audio', exact: true })
    .click();
  await expect(stage.getByText('Orbit', { exact: true })).toBeVisible();
  await expect.poll(readStage).not.toBe(emptyStage);
  expect(errors).toEqual([]);

  await pickDrawing(true);
  await page.getByRole('button', { name: 'Preview Drawing' }).click();
  await expect(page.getByRole('status')).toContainText('Try again');
  await expect(
    page.getByRole('button', { name: 'Send to Stage' }),
  ).toBeHidden();
  await expect(stage.getByText('Orbit', { exact: true })).toBeVisible();
});

test('the Stage renders both Rig types and releases their WebGL resources', async ({
  page,
}) => {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });

  const humanoid: Character = {
    id: 'humanoid-fixture',
    name: 'Dancer',
    rig_type: 'humanoid',
    slot: 2,
    rig_url: '/test-fixtures/humanoid/rig.json',
    texture_url: '/test-fixtures/humanoid/cutout.jpg',
  };
  await page.route(humanoid.rig_url, (route) =>
    route.fulfill({ json: humanoidRig }),
  );
  await page.route(humanoid.texture_url, (route) =>
    route.fulfill({ path: '../tests/fixtures/pose/upright.jpg' }),
  );

  await page.goto('/join');
  await page
    .getByLabel('Take or choose a picture')
    .setInputFiles('../tests/fixtures/pose/non-humanoid.png');
  await page.getByRole('button', { name: 'Preview Drawing' }).click();
  await page.getByLabel('Character name').fill('Cake');
  const upload = page.waitForResponse('**/commit');
  await page.getByRole('button', { name: 'Send to Stage' }).click();
  const response = await upload;
  expect(response.status()).toBe(201);
  const cake: Character = await response.json();
  expect(cake.rig_type).toBe('wobble');

  await page.addInitScript(() => {
    const gl = WebGL2RenderingContext.prototype;
    const { createBuffer, createTexture, deleteBuffer, deleteTexture } = gl;
    let buffers = 0;
    let textures = 0;
    const report = () => {
      document.documentElement.dataset.glBuffers = String(buffers);
      document.documentElement.dataset.glTextures = String(textures);
    };
    gl.createBuffer = function () {
      const buffer = createBuffer.call(this);
      if (buffer) buffers++;
      report();
      return buffer;
    };
    gl.createTexture = function () {
      const texture = createTexture.call(this);
      if (texture) textures++;
      report();
      return texture;
    };
    gl.deleteBuffer = function (buffer) {
      deleteBuffer.call(this, buffer);
      if (buffer) buffers--;
      report();
    };
    gl.deleteTexture = function (texture) {
      deleteTexture.call(this, texture);
      if (texture) textures--;
      report();
    };
  });

  let sendRoom: ((visible: boolean, playing?: boolean) => void) | undefined;
  await page.routeWebSocket('**/ws', (socket) => {
    const server = socket.connectToServer();
    server.onMessage((message) => {
      if (typeof message !== 'string') return;
      const event: ServerEvent = JSON.parse(message);
      if (event.type !== 'room_state') return;
      sendRoom = (visible, playing = false) =>
        socket.send(
          JSON.stringify({
            ...event,
            room: {
              ...event.room,
              characters: visible ? [cake, humanoid] : [],
              active_stage_count: visible ? 2 : 0,
              track_playing: playing,
            },
          }),
        );
      sendRoom(false);
    });
  });
  const gpuResources = () =>
    page.evaluate(() => {
      const { glBuffers, glTextures } = document.documentElement.dataset;
      return { buffers: Number(glBuffers), textures: Number(glTextures) };
    });
  await page.goto('/stage');
  await page
    .getByRole('button', { name: 'Start Stage & Audio', exact: true })
    .click();
  await expect(page.getByTestId('ws-status')).toHaveText('Live');
  await expect
    .poll(async () => (await gpuResources()).buffers)
    .toBeGreaterThan(0);
  const baseline = await gpuResources();

  const idle = page.waitForResponse('**/assets/motion/idle.bvh');
  const wave = page.waitForResponse('**/assets/motion/wave.bvh');
  expect(sendRoom).toBeDefined();
  sendRoom?.(true);
  expect((await idle).ok()).toBe(true);
  expect((await wave).ok()).toBe(true);
  await expect(page.getByText('Dancer', { exact: true })).toBeVisible();
  await expect(page.getByText('Cake', { exact: true })).toBeVisible();
  await expect
    .poll(async () => (await gpuResources()).textures)
    .toBeGreaterThanOrEqual(baseline.textures + 4);

  const dance = page.waitForResponse('**/assets/motion/dance.bvh');
  sendRoom?.(true, true);
  expect((await dance).ok()).toBe(true);
  sendRoom?.(false);
  await expect.poll(gpuResources).toEqual(baseline);
  expect(errors).toEqual([]);
});

test.describe('phone preview', () => {
  const { viewport, deviceScaleFactor, isMobile, hasTouch } =
    devices['Pixel 7'];
  test.use({ viewport, deviceScaleFactor, isMobile, hasTouch });

  test('higher cutout sensitivity includes a light mark in the preview', async ({
    page,
  }) => {
    await page.goto('/join');
    await page
      .getByLabel('Take or choose a picture')
      .setInputFiles('tests/fixtures/sensitivity.png');
    await page.getByRole('button', { name: 'Preview Drawing' }).tap();
    const preview = page.getByLabel('Drawing preview', { exact: true });
    await expect(preview).toBeVisible();
    // At low sensitivity, the cutout includes only the 40-pixel black figure and its margin.
    await expect(preview).toHaveAttribute('width', '42');
    const sensitivity = page.getByLabel('Cutout sensitivity');
    await sensitivity.fill('30');
    // The light mark extends the cutout by 20 pixels.
    await expect(preview).toHaveAttribute('width', '62');
    await sensitivity.fill('0');
    await expect(preview).toHaveAttribute('width', '42');
  });

  test('a Player can preview a Drawing, move a joint, and replace a Character on Stage', async ({
    page,
    context,
  }) => {
    test.setTimeout(60_000);
    const stage = await context.newPage();
    const errors: string[] = [];
    for (const tab of [page, stage]) {
      tab.on('pageerror', (error) => errors.push(error.message));
    }
    await stage.goto('/stage');
    await stage
      .getByRole('button', { name: 'Start Stage & Audio', exact: true })
      .tap();
    await expect(stage.getByTestId('ws-status')).toHaveText('Live');
    await page.goto('/join');

    const room = async (): Promise<RoomState> =>
      (await page.request.get('/api/room')).json();
    const preview = page.getByLabel('Drawing preview', { exact: true });
    const rigType = page.getByLabel('Rig type', { exact: true });
    const name = page.getByLabel('Character name');
    const pickDrawing = async (): Promise<DrawingPreview> => {
      const upload = page.waitForResponse(
        (response) => new URL(response.url()).pathname === '/api/previews',
      );
      await page
        .getByLabel('Take or choose a picture')
        .setInputFiles('../tests/fixtures/pose/non-humanoid.png');
      await page.getByRole('button', { name: 'Preview Drawing' }).tap();
      await expect(preview).toBeVisible();
      return (await upload).json();
    };
    const publish = async (): Promise<Character> => {
      const saved = page.waitForResponse(
        (response) =>
          response.request().method() === 'POST' &&
          response.url().endsWith('/commit'),
      );
      await page.getByRole('button', { name: 'Send to Stage' }).press('Enter');
      const response = await saved;
      expect(response.ok()).toBe(true);
      return response.json();
    };

    await pickDrawing();
    await name.fill('Preview Cake');
    await expect(stage.getByText('Preview Cake', { exact: true })).toHaveCount(
      0,
    );
    expect(
      (await room()).characters.some((item) => item.name === 'Preview Cake'),
    ).toBe(false);
    await expect(rigType).toHaveValue('wobble');

    const send = page.getByRole('button', { name: 'Send to Stage' });
    const initialWidth = await preview.getAttribute('width');
    const initialHeight = await preview.getAttribute('height');
    await page.getByRole('button', { name: 'Rotate 90°' }).tap();
    await expect(preview).toHaveAttribute('width', initialHeight ?? '');
    await expect(preview).toHaveAttribute('height', initialWidth ?? '');

    await page.getByLabel('Cutout sensitivity').fill('15');
    await expect(send).toBeEnabled();
    await rigType.selectOption('humanoid');
    await expect(send).toBeEnabled();
    await expect(
      page.getByText('Joints to check', { exact: true }),
    ).toBeVisible();
    await expect(page.getByText('Left wrist', { exact: true })).toBeVisible();
    const original = await publish();
    expect(original.rig_type).toBe('humanoid');
    const originalRig: Rig = await (
      await page.request.get(original.rig_url)
    ).json();
    expect(originalRig.bones).toHaveLength(17);
    await expect(stage.getByText(original.name, { exact: true })).toBeVisible();

    await page.reload();
    const replacement = await pickDrawing();
    await expect(
      page.getByRole('radio', { name: 'Update My Character' }),
    ).toBeChecked();
    await page.getByRole('button', { name: 'Rotate 90°' }).tap();
    await expect(preview).toHaveAttribute('width', initialHeight ?? '');
    await page.getByLabel('Cutout sensitivity').fill('15');
    await expect(send).toBeEnabled();
    await rigType.selectOption('humanoid');
    await expect(send).toBeEnabled();
    await expect(
      page.getByText('Joints to check', { exact: true }),
    ).toBeHidden();
    await preview.scrollIntoViewIfNeeded();
    const bounds = await preview.boundingBox();
    if (!bounds) throw new Error('Drawing preview is missing');
    const [hipX, hipY] = originalRig.bones[11].position;
    const x =
      bounds.x +
      (hipX * bounds.width) / Number(await preview.getAttribute('width'));
    const y =
      bounds.y +
      (hipY * bounds.height) / Number(await preview.getAttribute('height'));
    const phone = await context.newCDPSession(page);
    const nudge = page.waitForResponse(
      (response) =>
        response.url().endsWith(`/api/previews/${replacement.id}`) &&
        response.request().method() === 'POST' &&
        response.request().postDataJSON().nudged_joints?.[
          originalRig.bones[11].name
        ] !== undefined,
      { timeout: 10_000 },
    );
    await phone.send('Input.dispatchTouchEvent', {
      type: 'touchStart',
      touchPoints: [{ x, y }],
    });
    await phone.send('Input.dispatchTouchEvent', {
      type: 'touchMove',
      touchPoints: [{ x: x - 24, y }],
    });
    await phone.send('Input.dispatchTouchEvent', {
      type: 'touchEnd',
      touchPoints: [],
    });
    expect((await nudge).ok()).toBe(true);
    await expect(send).toBeEnabled();
    await name.fill('Nudged Cake');
    const refreshedTexture = stage.waitForResponse((response) =>
      response.url().endsWith('/cutout.png'),
    );
    const updated = await publish();
    expect(updated.id).toBe(original.id);
    expect(updated.slot).toBe(original.slot);
    expect(updated.rig_url).not.toBe(original.rig_url);
    expect((await refreshedTexture).url()).toBe(
      new URL(updated.texture_url, page.url()).href,
    );
    const updatedRig: Rig = await (
      await page.request.get(updated.rig_url)
    ).json();
    expect(updatedRig.bones[11].position[0]).toBeLessThan(hipX - 10);
    expect(updatedRig.bones[11].position[1]).toBeCloseTo(hipY, 0);
    expect(updatedRig.mesh.skin).not.toEqual(originalRig.mesh.skin);
    await expect(stage.getByText(updated.name, { exact: true })).toBeVisible();
    await expect(stage.getByText(original.name, { exact: true })).toHaveCount(
      0,
    );

    const wobble = await pickDrawing();
    await preview.scrollIntoViewIfNeeded();
    const wobbleBounds = await preview.boundingBox();
    if (!wobbleBounds) throw new Error('Drawing preview is missing');
    const [torsoX, torsoY] = wobble.bones[1].position;
    const mouseX =
      wobbleBounds.x +
      (torsoX * wobbleBounds.width) /
        Number(await preview.getAttribute('width'));
    const mouseY =
      wobbleBounds.y +
      (torsoY * wobbleBounds.height) /
        Number(await preview.getAttribute('height'));
    await page.mouse.move(mouseX, mouseY);
    await page.mouse.down();
    await page.mouse.move(mouseX + 24, mouseY);
    await page.mouse.up();
    await expect(send).toBeEnabled();
    await page.getByRole('radio', { name: 'Create New Character' }).check();
    await name.fill('New Cake');
    const fresh = await publish();
    expect(fresh.id).not.toBe(updated.id);
    const freshRig: Rig = await (await page.request.get(fresh.rig_url)).json();
    expect(freshRig.bones[1].position[0]).toBeGreaterThan(torsoX + 10);
    expect(freshRig.mesh.skin).toBeDefined();
    await expect(
      page.getByRole('radio', { name: 'Update My Character' }),
    ).toBeChecked();
    await expect(send).toBeEnabled();
    const repeated = await publish();
    expect(repeated.id).toBe(fresh.id);
    expect(repeated.slot).toBe(fresh.slot);
    await expect(stage.getByText(fresh.name, { exact: true })).toBeVisible();
    await expect(stage.getByText(updated.name, { exact: true })).toBeVisible();
    expect(errors).toEqual([]);
  });
});
