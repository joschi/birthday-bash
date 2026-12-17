import {
  type DrawingPreview,
  type Point,
  previewCanvas,
  type RigType,
} from './drawingPreview';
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

interface EditTarget {
  id: string;
  edit_key: string;
  name: string;
}

const storageKey = 'birthday-bash.character';

function lastCharacter(): EditTarget | undefined {
  try {
    const saved = JSON.parse(localStorage.getItem(storageKey) ?? 'null');
    if (
      typeof saved?.id === 'string' &&
      typeof saved.edit_key === 'string' &&
      typeof saved.name === 'string'
    )
      return saved;
  } catch {
    // The browser can block local storage.
  }
}

async function post<T>(
  url: string,
  body: FormData | object,
  signal: AbortSignal,
): Promise<T> {
  const response = await fetch(url, {
    method: 'POST',
    ...(body instanceof FormData
      ? { body }
      : {
          body: JSON.stringify(body),
          headers: { 'Content-Type': 'application/json' },
        }),
    signal,
  });
  if (!response.ok) throw new Error((await response.text()) || retry);
  return response.json();
}

function characterPublisher(signal: AbortSignal) {
  let current = lastCharacter();
  let pending: { payload: string; submission: string } | undefined;
  return {
    get current() {
      return current;
    },
    async send(preview: DrawingPreview, name: string, update: boolean) {
      const request = {
        revision: preview.revision,
        name,
        target:
          update && current
            ? { id: current.id, edit_key: current.edit_key }
            : undefined,
      };
      const payload = JSON.stringify(request);
      if (pending?.payload !== payload) {
        const bytes = crypto.getRandomValues(new Uint8Array(16));
        const submission = Array.from(bytes, (byte) =>
          byte.toString(16).padStart(2, '0'),
        ).join('');
        pending = { payload, submission };
      }
      const character = await post<Character & { edit_key: string }>(
        `/api/previews/${preview.id}/commit`,
        { ...request, submission: pending.submission },
        signal,
      );
      pending = undefined;
      current = {
        id: character.id,
        name: character.name,
        edit_key: character.edit_key,
      };
      try {
        localStorage.setItem(storageKey, JSON.stringify(current));
      } catch {
        // Keep the current Character until this page closes.
      }
      return character;
    },
  };
}

function requireElement<T extends Element>(
  root: ParentNode,
  selector: string,
): T {
  const element = root.querySelector<T>(selector);
  if (!element) throw new Error('Join form is missing a control');
  return element;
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
          <button type="submit">Preview Drawing</button>
        </form>
        <form class="join-form join-preview" hidden>
          <canvas class="drawing-preview" aria-label="Drawing preview"></canvas>
          <div class="joint-check" hidden>
            <strong>Joints to check</strong>
            <ul></ul>
          </div>
          <fieldset class="preview-controls">
            <label>
              Character name (optional)
              <input name="name" type="text" maxlength="40">
            </label>
            <button type="button" class="rotate-preview">Rotate 90°</button>
            <label>
              Cutout sensitivity
              <input name="sensitivity" type="range" min="-30" max="30" value="0">
            </label>
            <label for="preview-rig">Rig type</label>
            <select id="preview-rig" name="rig">
              <option value="humanoid">Humanoid Rig</option>
              <option value="wobble">Wobble Rig</option>
              <option value="four_leg" data-create-only>Four legs</option>
              <option value="winged" data-create-only>Two legs and two wings</option>
            </select>
          </fieldset>
          <fieldset class="character-choice" hidden>
            <legend>Send this Drawing</legend>
            <label><input type="radio" name="action" value="update"> Update My Character</label>
            <label><input type="radio" name="action" value="create" checked> Create New Character</label>
          </fieldset>
          <button type="button" class="retry-preview" hidden>Retry Preview</button>
          <button type="submit">Send to Stage</button>
        </form>
        <p class="join-status" role="status"></p>
      </div>
      <footer><a class="source-link" href="/source">Source and license</a></footer>
    </main>
  `;

  const upload = requireElement<HTMLFormElement>(root, 'form');
  const uploadButton = requireElement<HTMLButtonElement>(upload, 'button');
  const form = requireElement<HTMLFormElement>(root, '.join-preview');
  const controls = requireElement<HTMLFieldSetElement>(
    form,
    '.preview-controls',
  );
  const choice = requireElement<HTMLFieldSetElement>(form, '.character-choice');
  const jointCheck = requireElement<HTMLElement>(form, '.joint-check');
  const jointList = requireElement<HTMLUListElement>(jointCheck, 'ul');
  const name = requireElement<HTMLInputElement>(form, '[name="name"]');
  const rig = requireElement<HTMLSelectElement>(form, '[name="rig"]');
  const sensitivity = requireElement<HTMLInputElement>(
    form,
    '[name="sensitivity"]',
  );
  const rotate = requireElement<HTMLButtonElement>(form, '.rotate-preview');
  const retryPreview = requireElement<HTMLButtonElement>(
    form,
    '.retry-preview',
  );
  const send = requireElement<HTMLButtonElement>(form, '[type="submit"]');
  const update = requireElement<HTMLInputElement>(choice, '[value="update"]');
  const status = requireElement<HTMLElement>(root, '[role="status"]');
  const controller = new AbortController();
  const { signal } = controller;

  const publisher = characterPublisher(signal);
  let preview: DrawingPreview | undefined;
  let rotation = 0;
  let rigType: RigType | undefined;
  let renderedRotation = 0;
  const createOnlyRigs =
    rig.querySelectorAll<HTMLOptionElement>('[data-create-only]');
  const nudges: Record<RigType, Record<string, Point>> = {
    humanoid: {},
    wobble: {},
    four_leg: {},
    winged: {},
  };
  let timer: ReturnType<typeof setTimeout> | undefined;
  let busy = false;
  let dirty = false;
  const canvas = previewCanvas(
    requireElement(form, 'canvas'),
    signal,
    (joint, point) => {
      if (!preview) return;
      rigType ??= preview.rig_type;
      const [x, y] = preview.origin;
      nudges[rigType][joint] = [x + point[0], y + point[1]];
      void bake();
    },
  );

  function refreshControls() {
    for (const option of createOnlyRigs) {
      option.hidden = update.checked;
      option.disabled = update.checked;
    }
    controls.disabled = busy;
    choice.disabled = busy;
    uploadButton.disabled = busy || timer !== undefined;
    send.disabled = busy || dirty;
    retryPreview.hidden = busy || !dirty || timer !== undefined;
    canvas.setEnabled(!busy && !dirty);
  }

  function showJointCheck({ uncertain_joints }: DrawingPreview) {
    jointCheck.hidden = !uncertain_joints.length;
    jointList.replaceChildren(
      ...uncertain_joints.map((joint) => {
        const item = document.createElement('li');
        item.textContent =
          joint[0].toUpperCase() + joint.slice(1).replaceAll('_', ' ');
        return item;
      }),
    );
  }

  function showError(error: unknown) {
    if (!signal.aborted) {
      status.textContent = error instanceof Error ? error.message : retry;
    }
  }

  async function bake(publication = '') {
    if (!preview || busy) return;
    clearTimeout(timer);
    timer = undefined;
    busy = true;
    dirty = true;
    refreshControls();
    status.textContent = 'Updating the preview…';
    try {
      if (
        update.checked &&
        [...createOnlyRigs].some(({ value }) => value === rigType)
      ) {
        rigType = undefined;
      }
      const updated = await post<DrawingPreview>(
        `/api/previews/${preview.id}`,
        {
          rotation_steps: rotation,
          threshold_offset: sensitivity.valueAsNumber,
          rig_type: rigType,
          update_character: update.checked,
          nudged_joints: rigType && nudges[rigType],
        },
        signal,
      );
      await canvas.show(updated);
      showJointCheck(updated);
      preview = updated;
      rig.value = updated.rig_type;
      renderedRotation = rotation;
      dirty = false;
      status.textContent = publication;
    } catch (error) {
      showError(error);
      if (publication && !signal.aborted) {
        status.textContent = `${publication} ${status.textContent}`;
      }
    } finally {
      busy = false;
      refreshControls();
    }
  }

  upload.addEventListener(
    'submit',
    async (event) => {
      event.preventDefault();
      if (busy) return;
      const data = new FormData(upload);
      const file = data.get('drawing');
      if (!(file instanceof File) || !file.size) return;
      busy = true;
      preview = undefined;
      form.hidden = true;
      refreshControls();
      status.textContent = 'Preparing the Drawing…';
      try {
        data.set('drawing', await normalizeDrawing(file), 'drawing.jpg');
        update.checked = publisher.current !== undefined;
        const url = `/api/previews?update_character=${update.checked}`;
        const draft = await post<DrawingPreview>(url, data, signal);
        await canvas.show(draft);
        showJointCheck(draft);
        form.hidden = false;
        preview = draft;
        rotation = 0;
        renderedRotation = 0;
        sensitivity.value = '0';
        rigType = undefined;
        rig.value = preview.rig_type;
        for (const kind of Object.keys(nudges) as RigType[]) {
          nudges[kind] = {};
        }
        dirty = false;
        name.value = publisher.current?.name ?? '';
        choice.hidden = publisher.current === undefined;
        upload.reset();
        status.textContent = 'Drag a joint to move it.';
      } catch (error) {
        showError(error);
      } finally {
        busy = false;
        refreshControls();
      }
    },
    { signal },
  );

  rotate.addEventListener(
    'click',
    () => {
      if (!preview) return;
      const [width, height] = preview.drawing_size;
      const currentHeight =
        (rotation - renderedRotation) % 2 === 0 ? height : width;
      for (const points of Object.values(nudges)) {
        for (const [joint, [x, y]] of Object.entries(points)) {
          points[joint] = [currentHeight - 1 - y, x];
        }
      }
      rotation = (rotation + 1) % 4;
      void bake();
    },
    { signal },
  );

  sensitivity.addEventListener(
    'input',
    () => {
      clearTimeout(timer);
      dirty = true;
      timer = setTimeout(() => void bake(), 180);
      refreshControls();
    },
    { signal },
  );

  rig.addEventListener(
    'change',
    () => {
      rigType = rig.value as RigType;
      void bake();
    },
    { signal },
  );

  choice.addEventListener('change', () => void bake(), { signal });
  retryPreview.addEventListener('click', () => void bake(), { signal });

  form.addEventListener(
    'submit',
    async (event) => {
      event.preventDefault();
      if (busy || dirty || !preview) return;
      busy = true;
      refreshControls();
      status.textContent = 'Sending the Character…';
      try {
        const character = await publisher.send(
          preview,
          name.value,
          update.checked,
        );
        choice.hidden = publisher.current === undefined;
        name.value = character.name;
        const publication =
          character.slot === null
            ? `${character.name} is saved Backstage.`
            : `${character.name} is on Stage.`;
        if (update.checked) {
          status.textContent = publication;
        } else {
          update.checked = true;
          busy = false;
          await bake(publication);
        }
      } catch (error) {
        showError(error);
      } finally {
        busy = false;
        refreshControls();
      }
    },
    { signal },
  );

  return () => {
    clearTimeout(timer);
    controller.abort();
  };
}
