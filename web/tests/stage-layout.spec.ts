import { expect, test } from './fixtures/stage.mjs';

test('the Stage centers its rows and moves Characters when the roster changes', async ({
  page,
  request,
}) => {
  await page.goto('/join');
  const upload = (name: string) =>
    page.evaluate(async (name) => {
      const canvas = document.createElement('canvas');
      canvas.width = canvas.height = 120;
      const context = canvas.getContext('2d');
      if (!context) throw new Error('Canvas 2D is unavailable');
      context.fillStyle = 'white';
      context.fillRect(0, 0, 120, 120);
      context.fillStyle = 'black';
      context.fillRect(42, 24, 36, 72);
      const drawing = await new Promise<Blob>((resolve, reject) => {
        canvas.toBlob((blob) =>
          blob ? resolve(blob) : reject(new Error('PNG encoding failed')),
        );
      });
      const body = new FormData();
      body.append('name', name);
      body.append('drawing', drawing, 'drawing.png');
      const response = await fetch('/api/characters', { method: 'POST', body });
      if (!response.ok) throw new Error(await response.text());
      return (await response.json()) as { id: string; rig_url: string };
    }, name);
  const first = await upload('One');
  let disconnectSocket: (() => void) | undefined;
  await page.routeWebSocket('**/ws', (socket) => {
    socket.connectToServer();
    disconnectSocket = () => void socket.close();
  });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.clock.install();
  await page.goto('/stage');
  await page
    .getByRole('button', { name: 'Start Stage & Audio', exact: true })
    .click();
  const label = (name: string) => page.getByText(name, { exact: true });
  const position = (name: string) =>
    label(name).evaluate((element: HTMLElement) => ({
      x: Number.parseFloat(element.style.left),
      y: Number.parseFloat(element.style.top),
    }));
  await expect(label('One')).toBeVisible();
  expect((await position('One')).x).toBeCloseTo(50);

  await page.clock.pauseAt(new Date(Date.now() + 1000));
  const renderedCenter = async () => {
    const canvas = page.getByTestId('stage-canvas');
    await canvas.evaluate((element: HTMLCanvasElement) => {
      requestAnimationFrame(() => {
        const gl = element.getContext('webgl2');
        if (!gl) throw new Error('WebGL2 is unavailable');
        const width = Math.floor(gl.drawingBufferWidth * 0.6);
        const height = gl.drawingBufferHeight;
        const pixels = new Uint8Array(width * height * 4);
        gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
        let left = width;
        let right = -1;
        for (let index = 0; index < width * height; index++) {
          if (pixels[index * 4 + 3] < 240) continue;
          left = Math.min(left, index % width);
          right = Math.max(right, index % width);
        }
        element.dataset.renderedCenter = String(
          right < left ? NaN : ((left + right) * 50) / gl.drawingBufferWidth,
        );
      });
    });
    await page.clock.runFor(32);
    return Number(await canvas.getAttribute('data-rendered-center'));
  };
  const initialCenter = await renderedCenter();
  expect(Math.abs(initialCenter - 50)).toBeLessThan(3);

  const hostAction = async (action: object) => {
    const response = await request.post('/api/host', { data: action });
    expect(response.ok()).toBe(true);
  };
  await hostAction({ action: 'spotlight', id: first.id });
  const second = await upload('Two');
  await expect(label('Two')).toBeAttached();
  expect((await position('One')).x).toBeCloseTo(50);
  expect((await position('Two')).x).toBeGreaterThan(100);
  await page.clock.runFor(250);
  const movingCenter = await renderedCenter();
  const moving = await position('One');
  expect(moving.x).toBeLessThan(50);
  expect(movingCenter).toBeLessThan(initialCenter - 5);
  expect(Math.abs(movingCenter - moving.x)).toBeLessThan(3);
  expect((await position('Two')).x).toBeGreaterThan(moving.x);
  const spotlight = page.getByTestId('stage-spotlight');
  const spotlightLeft = () =>
    spotlight.evaluate((element: HTMLElement) =>
      Number.parseFloat(element.style.left),
    );
  expect(await spotlightLeft()).toBeCloseTo(moving.x);

  await hostAction({ action: 'send_backstage', id: second.id });
  await expect(page.getByTestId('stage-count')).toHaveText('1/10 on Stage');
  expect((await position('One')).x).toBeCloseTo(moving.x);
  await expect(label('Two')).toBeAttached();
  await page.clock.runFor(1500);
  expect((await position('One')).x).toBeCloseTo(50);
  await expect(label('Two')).toHaveCount(0);

  for (const name of ['Three', 'Four', 'Five']) {
    await upload(name);
    await expect(label(name)).toBeAttached();
  }
  const hold = () => {
    let release: (() => void) | undefined;
    const ready = new Promise<void>((resolve) => {
      release = resolve;
    });
    return { ready, release: () => release?.() };
  };
  const entrance = hold();
  await page.route(
    '**/characters/*/rig.json',
    async (route) => {
      await entrance.ready;
      await route.continue();
    },
    { times: 1 },
  );
  await upload('Six');
  await upload('Seven');
  await upload('Eight');
  await expect(label('Eight')).toBeAttached();
  entrance.release();
  await expect(label('Six')).toBeAttached();
  expect((await position('Six')).x).toBeLessThan(0);
  await page.clock.runFor(1500);
  const names = ['Three', 'Four', 'Five', 'Six', 'Seven', 'Eight'];
  const [one, ...rest] = await Promise.all(['One', ...names].map(position));
  expect(rest.map(({ y }) => y)).toEqual([
    one.y,
    one.y,
    rest[2].y,
    rest[2].y,
    rest[2].y,
    rest[2].y,
  ]);
  expect(rest[2].y).toBeGreaterThan(one.y);
  expect((one.x + rest[1].x) / 2).toBeCloseTo(50);
  expect((rest[2].x + rest[5].x) / 2).toBeCloseTo(50);
  const qr = await page.getByTestId('stage-qr').boundingBox();
  const nameplate = await label('One').boundingBox();
  if (!qr || !nameplate) throw new Error('The Stage overlay did not render');
  expect(qr.y + qr.height).toBeLessThan(nameplate.y);

  for (const name of ['Nine', 'Ten', 'Eleven']) await upload(name);
  await expect(label('Eleven')).toBeAttached();
  const replacement = await upload('Twelve');
  await page.clock.runFor(1500);
  const place = await position('One');
  const rigPath = `**${replacement.rig_url}`;
  const replacementRig = hold();
  await page.route(rigPath, async (route) => {
    await replacementRig.ready;
    await route.continue();
  });
  const fetching = page.waitForRequest(rigPath);
  await hostAction({
    action: 'bring_on_stage',
    id: replacement.id,
    replace_id: first.id,
  });
  await fetching;
  await page.clock.runFor(3500);
  expect(await position('One')).toEqual(place);
  replacementRig.release();
  await expect(label('Twelve')).toBeAttached();
  await page.clock.runFor(250);
  expect((await position('One')).x).toBeLessThan(place.x);
  expect((await position('Twelve')).x).toBeLessThan(place.x);
  await page.clock.runFor(1500);
  await expect(label('One')).toHaveCount(0);
  expect(await position('Twelve')).toEqual(place);
  await expect(page.getByTestId('stage-count')).toHaveText('10/10 on Stage');

  if (!disconnectSocket) throw new Error('The Stage WebSocket did not connect');
  disconnectSocket();
  await expect(page.getByTestId('ws-status')).toHaveText('Reconnecting…');
  await hostAction({ action: 'clear_stage' });
  await hostAction({ action: 'bring_on_stage', id: replacement.id });
  await page.clock.runFor(1500);
  await expect(page.getByTestId('stage-count')).toHaveText('1/10 on Stage');
  expect((await position('Twelve')).x).toBeCloseTo(50);
  await expect(page.locator('.stage-nameplate')).toHaveCount(1);
});
