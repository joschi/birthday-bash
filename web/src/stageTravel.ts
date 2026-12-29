import { MathUtils } from 'three';
import type { Character } from './types';

interface StagePosition {
  readonly x: number;
  readonly y: number;
  readonly depth: number;
  readonly cellWidth: number;
}

function stagePosition(index: number, count: number): StagePosition {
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

function offStage(position: StagePosition): StagePosition {
  const margin = position.cellWidth / 2 + 0.03;
  return { ...position, x: position.x < 0.5 ? -margin : 1 + margin };
}

interface StageMove {
  from: StagePosition;
  to: StagePosition;
  start: number;
  duration: number;
  initialStrength: number;
}

export interface TravelPose {
  readonly strength: number;
  readonly direction: number;
}

function startMove(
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

function sampleMove(move: StageMove, now: number) {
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

interface StagePlacement {
  readonly position: StagePosition;
  readonly ready: boolean;
  readonly departing: boolean;
  readonly travel?: TravelPose;
}

interface Entry {
  slot: number | null;
  position: StagePosition;
  ready: boolean;
  departing: boolean;
  travel?: TravelPose;
  move?: StageMove;
  waitingFor?: string;
}

function moveTo(entry: Entry, target: StagePosition, now: number) {
  const current = entry.move?.to ?? entry.position;
  if (
    target.x === current.x &&
    target.y === current.y &&
    target.depth === current.depth &&
    target.cellWidth === current.cellWidth
  )
    return;
  const strength = entry.move ? sampleMove(entry.move, now).travel.strength : 0;
  entry.move = startMove(entry.position, target, now, strength);
  if (!entry.move) entry.position = target;
}

export function createStageTravel() {
  const entries = new Map<string, Entry>();

  function startExit(id: string, entry: Entry, now: number) {
    entry.waitingFor = undefined;
    moveTo(entry, offStage(entry.position), now);
    if (!entry.move) entries.delete(id);
  }

  return {
    setRoster(
      roster: readonly Character[],
      now: number,
      mode: 'snapshot' | 'update',
    ) {
      const initial = mode === 'snapshot';
      const characters = roster
        .filter(({ slot }) => slot !== null)
        .sort((a, b) => (a.slot ?? 0) - (b.slot ?? 0));
      const active = new Set(characters.map(({ id }) => id));
      const previousCount = [...entries.values()].filter(
        ({ departing }) => !departing,
      ).length;
      const incomingBySlot = new Map(
        characters
          .filter(({ id }) => !entries.get(id)?.ready)
          .map(({ id, slot }) => [slot, id]),
      );
      for (const [id, entry] of entries) {
        if (active.has(id)) continue;
        if (initial || !entry.ready) {
          entries.delete(id);
        } else if (entry.waitingFor && !active.has(entry.waitingFor)) {
          startExit(id, entry, now);
        } else if (!entry.departing) {
          entry.departing = true;
          const replacement = incomingBySlot.get(entry.slot);
          if (previousCount === characters.length && replacement) {
            entry.move = undefined;
            entry.waitingFor = replacement;
          } else {
            startExit(id, entry, now);
          }
        }
      }

      for (const [index, { id, slot }] of characters.entries()) {
        const target = stagePosition(index, characters.length);
        const entry: Entry = entries.get(id) ?? {
          slot,
          position: initial ? target : offStage(target),
          ready: false,
          departing: false,
        };
        entry.slot = slot;
        entry.departing = false;
        entry.waitingFor = undefined;
        if (initial) {
          entry.position = target;
          entry.move = undefined;
          entry.travel = undefined;
        } else {
          moveTo(entry, target, now);
        }
        entries.set(id, entry);
      }
      return characters;
    },
    reportRig(id: string, result: 'loaded' | 'failed', now: number) {
      const entry = entries.get(id);
      if (!entry) return;
      if (result === 'loaded') {
        if (!entry.ready && entry.move) {
          const target = entry.move.to;
          entry.position = offStage(target);
          entry.move = startMove(entry.position, target, now, 0);
        }
        entry.ready = true;
      }
      for (const [outgoingId, outgoing] of entries) {
        if (outgoing.waitingFor === id) startExit(outgoingId, outgoing, now);
      }
    },
    advance(now: number) {
      for (const [id, entry] of entries) {
        const sample = entry.ready && entry.move && sampleMove(entry.move, now);
        entry.travel = sample ? sample.travel : undefined;
        if (!sample) continue;
        if (sample.finished && entry.departing) {
          entries.delete(id);
          continue;
        }
        entry.position = sample.position;
        if (sample.finished) entry.move = undefined;
      }
    },
    placement(id: string): StagePlacement | undefined {
      return entries.get(id);
    },
  };
}
