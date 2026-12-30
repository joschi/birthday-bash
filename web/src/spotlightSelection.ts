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
      roster = characters
        .flatMap(({ id, slot }) => (slot === null ? [] : [{ id, slot }]))
        .sort((a, b) => a.slot - b.slot);
      host = hostId;
      selected = roster.find(({ id }) => id === selected?.id) ?? selected;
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
