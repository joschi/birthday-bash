import type { RigBone } from './characterDeformer';
import type { Character } from './types';

export type Point = readonly [number, number];
export type RigType = Character['rig_type'];

export interface DrawingPreview {
  id: string;
  revision: string;
  texture_url: string;
  rig_type: RigType;
  bones: RigBone[];
  uncertain_joints: string[];
  origin: Point;
  drawing_size: Point;
}

export function previewCanvas(
  canvas: HTMLCanvasElement,
  signal: AbortSignal,
  onNudge: (name: string, point: Point) => void,
) {
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error('Drawing preview is unavailable');

  let texture: HTMLImageElement | undefined;
  let bones: RigBone[] = [];
  let uncertain = new Set<string>();
  let drag:
    | { pointer: number; index: number; start: Point; point: Point }
    | undefined;
  let enabled = false;
  let handles: Point[] = [];

  const draw = () => {
    if (!texture || !canvas.clientWidth) return;
    const scale = canvas.width / canvas.clientWidth;
    const position = (index: number) =>
      index === drag?.index ? drag.point : bones[index].position;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(texture, 0, 0);
    ctx.strokeStyle = '#303d75';
    ctx.lineWidth = 2 * scale;
    ctx.beginPath();
    for (const [index, bone] of bones.entries()) {
      if (bone.parent === null) continue;
      ctx.moveTo(...position(bone.parent));
      ctx.lineTo(...position(index));
    }
    ctx.stroke();
    handles = bones.map((_, index) => position(index));
    const groups = new Map<string, number[]>();
    for (const [index, [x, y]] of handles.entries()) {
      const key = `${x}/${y}`;
      const group = groups.get(key) ?? [];
      group.push(index);
      groups.set(key, group);
    }
    for (const group of groups.values()) {
      if (group.length === 1) continue;
      const radius = Math.min(14 * scale, canvas.width / 3, canvas.height / 3);
      const [x, y] = handles[group[0]];
      const centerX = Math.max(radius, Math.min(canvas.width - radius, x));
      const centerY = Math.max(radius, Math.min(canvas.height - radius, y));
      for (const [order, index] of group.entries()) {
        const angle = (order * 2 * Math.PI) / group.length;
        handles[index] = [
          centerX + radius * Math.cos(angle),
          centerY + radius * Math.sin(angle),
        ];
      }
    }
    for (const [index, [x, y]] of handles.entries()) {
      const needsCheck = uncertain.has(bones[index].name);
      ctx.fillStyle = needsCheck ? '#ff795f' : '#ffcb63';
      ctx.beginPath();
      ctx.arc(x, y, (needsCheck ? 7 : 5) * scale, 0, 2 * Math.PI);
      ctx.fill();
      ctx.stroke();
      if (needsCheck) {
        ctx.beginPath();
        ctx.moveTo(x, y - 3 * scale);
        ctx.lineTo(x, y + 3 * scale);
        ctx.stroke();
      }
    }
  };

  const resize = new ResizeObserver(draw);
  resize.observe(canvas);
  signal.addEventListener('abort', () => resize.disconnect(), { once: true });
  const pointFromEvent = (event: PointerEvent): Point => {
    const rect = canvas.getBoundingClientRect();
    return [
      ((event.clientX - rect.left) * canvas.width) / rect.width,
      ((event.clientY - rect.top) * canvas.height) / rect.height,
    ];
  };
  canvas.addEventListener(
    'pointerdown',
    (event) => {
      if (!enabled || drag || event.button !== 0) return;
      const start = pointFromEvent(event);
      let distance = (22 * canvas.width) / canvas.clientWidth;
      let index = -1;
      for (const [candidate, [x, y]] of handles.entries()) {
        const current = Math.hypot(x - start[0], y - start[1]);
        if (current < distance) {
          distance = current;
          index = candidate;
        }
      }
      if (index < 0) return;
      drag = {
        pointer: event.pointerId,
        index,
        start,
        point: bones[index].position,
      };
      canvas.setPointerCapture(event.pointerId);
    },
    { signal },
  );
  canvas.addEventListener(
    'pointermove',
    (event) => {
      if (drag?.pointer !== event.pointerId) return;
      const [x, y] = pointFromEvent(event);
      const [jointX, jointY] = bones[drag.index].position;
      drag.point = [
        Math.max(0, Math.min(canvas.width - 1, jointX + x - drag.start[0])),
        Math.max(0, Math.min(canvas.height - 1, jointY + y - drag.start[1])),
      ];
      draw();
    },
    { signal },
  );
  const finish = (event: PointerEvent) => {
    if (drag?.pointer !== event.pointerId) return;
    const { point, index } = drag;
    drag = undefined;
    if (event.type === 'pointerup' && point !== bones[index].position) {
      bones[index] = { ...bones[index], position: point };
      uncertain.delete(bones[index].name);
      onNudge(bones[index].name, point);
    }
    draw();
  };
  for (const event of ['pointerup', 'pointercancel', 'lostpointercapture']) {
    canvas.addEventListener(event as 'pointerup', finish, { signal });
  }

  return {
    async show(preview: DrawingPreview) {
      const image = new Image();
      image.src = preview.texture_url;
      await image.decode();
      signal.throwIfAborted();
      bones = [...preview.bones];
      uncertain = new Set(preview.uncertain_joints);
      texture = image;
      canvas.width = image.naturalWidth;
      canvas.height = image.naturalHeight;
      canvas.style.setProperty(
        '--preview-aspect',
        String(canvas.width / canvas.height),
      );
      draw();
    },
    setEnabled(value: boolean) {
      enabled = value;
      if (!enabled && drag) {
        drag = undefined;
        draw();
      }
    },
  };
}
