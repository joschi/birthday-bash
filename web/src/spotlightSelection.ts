import type { PerformanceFrame } from './performanceTrack';
import type { createStageTravel } from './stageTravel';
import type { Character } from './types';

type CueFrame = {
  track: PerformanceFrame['track'];
  cue?: { turn: number };
};

type OnStage = Pick<Character, 'id'> & { slot: number };
type TurnPosition =
  | { kind: 'selected'; id: string; slot: number }
  // An absent start slot keeps the search at the beginning of the roster.
  | { kind: 'handoff'; formerId: string; startSlot?: number };

export function createSpotlightSelection() {
  let roster: OnStage[] = [];
  let host: string | null = null;
  let previousTrack: CueFrame['track'] | undefined;
  let previousTurn: number | undefined;
  let position: TurnPosition | undefined;

  return {
    setRoster(
      characters: readonly Pick<Character, 'id' | 'slot'>[],
      hostId: string | null,
      mode: 'snapshot' | 'update',
    ) {
      const nextRoster = characters
        .flatMap(({ id, slot }) => (slot === null ? [] : [{ id, slot }]))
        .sort((a, b) => a.slot - b.slot);
      if (position) {
        const { kind } = position;
        const id = kind === 'selected' ? position.id : position.formerId;
        const slot = kind === 'selected' ? position.slot : position.startSlot;
        const current = nextRoster.find((entry) => entry.id === id);
        if (current) {
          position = { kind: 'selected', ...current };
        } else if (slot !== undefined && mode === 'snapshot') {
          const currentSlots = new Map(
            nextRoster.map((entry) => [entry.id, entry.slot]),
          );
          const firstSlot = kind === 'selected' ? slot + 1 : slot;
          const successor = roster.find(
            (entry) => entry.slot >= firstSlot && currentSlots.has(entry.id),
          );
          position = {
            kind: 'handoff',
            formerId: id,
            startSlot: successor && currentSlots.get(successor.id),
          };
        } else if (slot !== undefined) {
          const previousSlots = new Map(
            roster.map((entry) => [entry.id, entry.slot]),
          );
          let missingPredecessors = roster.filter(
            (entry) => entry.slot < slot,
          ).length;
          let handoffSlot = 0;
          for (const entry of nextRoster) {
            const previousSlot = previousSlots.get(entry.id);
            if (previousSlot === undefined) continue;
            if (previousSlot === slot) {
              // Keep the pending handoff at this Character's new slot.
              handoffSlot = entry.slot;
              break;
            }
            if (previousSlot > slot) {
              // Use the next known Character to account for compaction.
              if (missingPredecessors > 0) {
                handoffSlot = Math.min(slot, entry.slot);
              }
              break;
            }
            missingPredecessors--;
            handoffSlot = entry.slot + 1;
          }
          position = { kind: 'handoff', formerId: id, startSlot: handoffSlot };
        }
      }
      roster = nextRoster;
      host = hostId;
    },

    select(
      frame: CueFrame | null,
      travel: Pick<ReturnType<typeof createStageTravel>, 'placement'>,
    ) {
      const turn = frame?.cue?.turn;
      if (turn === undefined) {
        position = undefined;
      } else {
        const elapsedTurns =
          previousTurn !== undefined &&
          turn >= previousTurn &&
          frame?.track === previousTrack
            ? turn - previousTurn
            : undefined;
        const placement =
          position?.kind === 'selected'
            ? travel.placement(position.id)
            : undefined;
        const stillOnStage = placement?.ready && !placement.departing;

        if (elapsedTurns !== 0 || !stillOnStage) {
          const eligible = roster.filter(({ id }) => {
            const entry = travel.placement(id);
            return entry?.ready && !entry.departing;
          });
          let index = turn;
          if (elapsedTurns !== undefined && position) {
            const slot =
              position.kind === 'selected'
                ? position.slot
                : (position.startSlot ?? 0);
            const successor = eligible.findIndex((entry) =>
              stillOnStage ? entry.slot > slot : entry.slot >= slot,
            );
            index = Math.max(0, successor) + Math.max(0, elapsedTurns - 1);
          }
          if (eligible.length) {
            position = {
              kind: 'selected',
              ...eligible[index % eligible.length],
            };
          } else if (elapsedTurns !== 0 || position?.kind !== 'handoff') {
            position = undefined;
          }
        }
      }
      previousTrack = frame?.track;
      previousTurn = turn;
      if (host !== null) {
        const placement = travel.placement(host);
        return placement?.ready && !placement.departing ? host : null;
      }
      return position?.kind === 'selected' ? position.id : null;
    },
  };
}
