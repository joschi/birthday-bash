import type { PerformanceFrame } from './performanceTrack';
import type { createStageTravel } from './stageTravel';
import type { Character } from './types';

type CueFrame = {
  track: PerformanceFrame['track'];
  cue?: { turn: number };
};

type OnStage = Pick<Character, 'id'> & { slot: number };

export function createSpotlightSelection() {
  let roster: OnStage[] = [];
  let host: string | null = null;
  let previousTrack: CueFrame['track'] | undefined;
  let previousTurn: number | undefined;
  let selected: OnStage | undefined;

  return {
    setRoster(
      characters: readonly Pick<Character, 'id' | 'slot'>[],
      hostId: string | null,
    ) {
      const nextRoster = characters
        .flatMap(({ id, slot }) => (slot === null ? [] : [{ id, slot }]))
        .sort((a, b) => a.slot - b.slot);
      if (selected) {
        const { id, slot } = selected;
        const current = nextRoster.find((entry) => entry.id === id);
        if (current) {
          selected = current;
        } else {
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
          selected = { id, slot: handoffSlot };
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
        selected = undefined;
      } else {
        const elapsedTurns =
          previousTurn !== undefined &&
          turn >= previousTurn &&
          frame?.track === previousTrack
            ? turn - previousTurn
            : undefined;
        const placement = selected && travel.placement(selected.id);
        const stillOnStage = placement?.ready && !placement.departing;

        if (elapsedTurns !== 0 || !stillOnStage) {
          const eligible = roster.filter(({ id }) => {
            const entry = travel.placement(id);
            return entry?.ready && !entry.departing;
          });
          let index = turn;
          if (elapsedTurns !== undefined && selected) {
            const slot = selected.slot;
            const successor = eligible.findIndex((entry) =>
              stillOnStage ? entry.slot > slot : entry.slot >= slot,
            );
            index = Math.max(0, successor) + Math.max(0, elapsedTurns - 1);
          }
          selected = eligible.length
            ? eligible[index % eligible.length]
            : undefined;
        }
      }
      previousTrack = frame?.track;
      previousTurn = turn;
      if (host !== null) {
        const placement = travel.placement(host);
        return placement?.ready && !placement.departing ? host : null;
      }
      return selected?.id ?? null;
    },
  };
}
