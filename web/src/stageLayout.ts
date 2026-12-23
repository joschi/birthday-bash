import { MathUtils } from 'three';

export interface StagePosition {
  x: number;
  y: number;
  depth: number;
  cellWidth: number;
}

export function stagePosition(index: number, count: number): StagePosition {
  const backCount = count > 5 ? Math.floor(count / 2) : 0;
  const back = index < backCount;
  const columns = back ? backCount : count - backCount;
  const column = back ? index : index - backCount;
  const cellWidth = (back ? 0.76 : 0.9) / Math.max(columns, 3);
  return {
    x: 0.5 + (column - (columns - 1) / 2) * cellWidth,
    y: back ? -1.54 : backCount ? -3.75 : -3.15,
    depth: back ? 0 : 1,
    cellWidth,
  };
}

export function offStage(position: StagePosition): StagePosition {
  const margin = position.cellWidth / 2 + 0.03;
  return { ...position, x: position.x < 0.5 ? -margin : 1 + margin };
}

export interface StageMove {
  from: StagePosition;
  to: StagePosition;
  start: number;
  duration: number;
  initialStrength: number;
}

export interface TravelPose {
  strength: number;
  direction: number;
}

export function startMove(
  from: StagePosition,
  to: StagePosition,
  start: number,
  initialStrength: number,
): StageMove | undefined {
  const distance = Math.hypot((to.x - from.x) * 2, (to.y - from.y) / 3);
  if (
    distance < 0.001 &&
    from.cellWidth === to.cellWidth &&
    from.depth === to.depth
  )
    return;
  const duration = MathUtils.clamp(340 + 420 * distance, 340, 950);
  return { from, to, start, duration, initialStrength };
}

export function sampleMove(move: StageMove, now: number) {
  const { from, to, initialStrength } = move;
  const progress = MathUtils.clamp((now - move.start) / move.duration, 0, 1);
  const eased = progress * progress * (3 - 2 * progress);
  const strength = Math.min(
    MathUtils.lerp(initialStrength, 1, Math.min(1, progress * 5)),
    (1 - progress) * 5,
  );
  return {
    position: {
      x: MathUtils.lerp(from.x, to.x, eased),
      y: MathUtils.lerp(from.y, to.y, eased),
      depth: MathUtils.lerp(from.depth, to.depth, eased),
      cellWidth: MathUtils.lerp(from.cellWidth, to.cellWidth, eased),
    },
    travel: { strength, direction: to.x < from.x ? -1 : 1 },
    finished: progress === 1,
  };
}
