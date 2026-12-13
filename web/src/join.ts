import type { Character } from './types';

const maxSide = 1600;
const retry = 'Try again. Take a clear picture of the Drawing in good light.';

function toJpeg(source: CanvasImageSource, width: number, height: number) {
  const scale = Math.min(1, maxSide / Math.max(width, height));
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(width * scale));
  canvas.height = Math.max(1, Math.round(height * scale));
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error(retry);
  ctx.fillStyle = '#fff';
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.drawImage(source, 0, 0, canvas.width, canvas.height);
  return new Promise<Blob>((resolve, reject) => {
    canvas.toBlob(
      (jpeg) => (jpeg ? resolve(jpeg) : reject(new Error(retry))),
      'image/jpeg',
      0.85,
    );
  });
}

async function normalizeDrawing(file: File): Promise<Blob> {
  const bitmap =
    typeof createImageBitmap === 'function'
      ? await createImageBitmap(file, { imageOrientation: 'from-image' }).catch(
          () => null,
        )
      : null;
  if (bitmap) {
    try {
      return await toJpeg(bitmap, bitmap.width, bitmap.height);
    } finally {
      bitmap.close();
    }
  }

  // Safari can decode some camera files in an image element.
  const url = URL.createObjectURL(file);
  try {
    const image = new Image();
    await new Promise<void>((resolve, reject) => {
      image.onload = () => resolve();
      image.onerror = () => reject(new Error(retry));
      image.src = url;
    });
    return await toJpeg(image, image.naturalWidth, image.naturalHeight);
  } finally {
    URL.revokeObjectURL(url);
  }
}

export function mountJoin(root: HTMLElement): () => void {
  root.innerHTML = `
    <main class="panel-shell">
      <div class="card">
        <h1>Join Birthday Bash</h1>
        <p>Draw one Character on light paper with a dark marker. Keep it inside the picture.</p>
        <form class="join-form">
          <label>
            Take or choose a picture
            <input name="drawing" type="file" accept="image/*,.heic,.heif" capture="environment" required>
          </label>
          <label>
            Character name (optional)
            <input name="name" type="text" maxlength="40">
          </label>
          <button type="submit">Send to Stage</button>
          <p role="status"></p>
        </form>
      </div>
    </main>
  `;

  const form = root.querySelector<HTMLFormElement>('form');
  const status = root.querySelector<HTMLElement>('[role="status"]');
  const button = root.querySelector<HTMLButtonElement>('button');
  if (!form || !status || !button) throw new Error('Join form is missing');
  const controller = new AbortController();
  form.addEventListener(
    'submit',
    async (event) => {
      event.preventDefault();
      if (button.disabled) return;
      const upload = new FormData(form);
      const file = upload.get('drawing');
      if (!(file instanceof File) || !file.size) return;
      button.disabled = true;
      status.textContent = 'Preparing the Drawing…';
      try {
        upload.set('drawing', await normalizeDrawing(file), 'drawing.jpg');
        status.textContent = 'Sending the Drawing…';
        const response = await fetch('/api/characters', {
          method: 'POST',
          body: upload,
          signal: controller.signal,
        });
        if (!response.ok) {
          status.textContent = (await response.text()) || retry;
          return;
        }
        const character: Character = await response.json();
        status.textContent =
          character.slot === null
            ? `${character.name} is saved Backstage. The Stage is full.`
            : `${character.name} is on Stage.`;
        form.reset();
      } catch {
        status.textContent = retry;
      } finally {
        button.disabled = false;
      }
    },
    { signal: controller.signal },
  );

  return () => controller.abort();
}
