import { expect, test } from '@playwright/test';
import { performanceTracks } from '../src/performanceTrack';
import { createSpotlightSelection } from '../src/spotlightSelection';
import { createStageTravel } from '../src/stageTravel';
import type { Character } from '../src/types';

function setup() {
  const spotlight = createSpotlightSelection();
  const travel = createStageTravel();

  function roster(
    names: string[],
    host: string | null = null,
    snapshot = false,
  ) {
    const characters: Character[] = names.map((id, slot) => ({
      id,
      name: id,
      slot,
      rig_type: 'wobble',
      rig_url: '/rig.json',
      texture_url: '/texture.png',
    }));
    const mode = snapshot ? 'snapshot' : 'update';
    spotlight.setRoster(travel.setRoster(characters, 0, mode), host, mode);
  }

  return {
    roster,
    load: (id: string) => travel.reportRig(id, 'loaded', 0),
    fail: (id: string) => travel.reportRig(id, 'failed', 0),
    select: (turn: number | null, track = performanceTracks.twinkle) =>
      spotlight.select(turn === null ? null : { track, cue: { turn } }, travel),
  };
}

test('the automatic Spotlight advances in Stage roster order and wraps', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C']);
  stage.load('C');
  stage.load('A');
  stage.load('B');
  expect(stage.select(0)).toBe('A');
  expect(stage.select(1)).toBe('B');
  expect(stage.select(2)).toBe('C');
  expect(stage.select(3)).toBe('A');
});

test('the Host selection takes priority while automatic turns continue', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C'], 'C');
  stage.load('B');
  expect(stage.select(0)).toBeNull();

  stage.fail('C');
  expect(stage.select(0)).toBeNull();
  stage.load('C');
  expect(stage.select(0)).toBe('C');
  stage.load('A');
  expect(stage.select(1)).toBe('C');

  stage.roster(['A', 'B', 'C']);
  expect(stage.select(1)).toBe('C');
  expect(stage.select(2)).toBe('A');
});

test('a late Rig load does not interrupt an automatic turn under a Host override', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C', 'D'], 'A');
  for (const id of ['A', 'B', 'D']) stage.load(id);
  expect(stage.select(1)).toBe('A');
  expect(stage.select(2)).toBe('A');

  stage.load('C');
  stage.roster(['A', 'B', 'C', 'D']);
  expect(stage.select(2)).toBe('D');
});

test('a late replacement waits while the successor finishes the turn', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C']);
  for (const id of ['A', 'B', 'C']) stage.load(id);
  expect(stage.select(1)).toBe('B');

  stage.roster(['A', 'D', 'C']);
  expect(stage.select(1)).toBe('C');
  stage.load('D');
  expect(stage.select(1)).toBe('C');
  expect(stage.select(2)).toBe('A');
  expect(stage.select(3)).toBe('D');
});

test('a ready replacement can take over the vacated position', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C']);
  for (const id of ['A', 'B', 'C']) stage.load(id);
  expect(stage.select(1)).toBe('B');

  stage.roster(['A', 'D', 'C']);
  stage.load('D');
  expect(stage.select(1)).toBe('D');
});

test('a ready replacement keeps its turn when an earlier Character leaves before selection', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C', 'D']);
  for (const id of ['A', 'B', 'C', 'D']) stage.load(id);
  expect(stage.select(1)).toBe('B');

  stage.roster(['A', 'E', 'C', 'D']);
  stage.load('E');
  stage.roster(['E', 'C', 'D']);
  expect(stage.select(1)).toBe('E');
  expect(stage.select(2)).toBe('C');
});

test('a new Character in a lower position does not change skipped turns', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C']);
  for (const id of ['A', 'B', 'C']) stage.load(id);
  expect(stage.select(1)).toBe('B');

  stage.roster(['D', 'A', 'B', 'C']);
  stage.load('D');
  expect(stage.select(3)).toBe('D');
});

test('a reconnect keeps the current Character and updates its position', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C']);
  for (const id of ['A', 'B', 'C']) stage.load(id);
  expect(stage.select(1)).toBe('B');

  stage.roster(['B', 'C'], null, true);
  expect(stage.select(1)).toBe('B');
  expect(stage.select(2)).toBe('C');
});

test('a reconnect starts at the beginning when no former successor remains', () => {
  const stage = setup();
  stage.roster(['A', 'B']);
  stage.load('A');
  stage.load('B');
  expect(stage.select(1)).toBe('B');

  stage.roster(['A', 'D'], null, true);
  stage.load('D');
  expect(stage.select(1)).toBe('A');
  expect(stage.select(2)).toBe('D');
});

test('a reconnect hands the Spotlight to the next Character after compaction', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C', 'D']);
  for (const id of ['A', 'B', 'C', 'D']) stage.load(id);
  expect(stage.select(1)).toBe('B');

  stage.roster(['C', 'D'], null, true);
  expect(stage.select(1)).toBe('C');
  expect(stage.select(2)).toBe('D');
});

for (const snapshot of [false, true]) {
  const delivery = snapshot ? 'a reconnect snapshot' : 'separate live updates';
  test(`the Spotlight skips an earlier replacement after ${delivery}`, () => {
    const stage = setup();
    stage.roster(['A', 'B', 'C']);
    for (const id of ['A', 'B', 'C']) stage.load(id);
    expect(stage.select(1)).toBe('B');

    if (!snapshot) {
      stage.roster(['D', 'B', 'C']);
      stage.load('D');
      expect(stage.select(1)).toBe('B');
    }

    stage.roster(['D', 'C'], null, snapshot);
    if (snapshot) stage.load('D');
    expect(stage.select(1)).toBe('C');
    expect(stage.select(2)).toBe('D');
  });
}

test('live updates give the turn to a ready replacement after compaction', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C']);
  for (const id of ['A', 'B', 'C']) stage.load(id);
  expect(stage.select(1)).toBe('B');

  stage.roster(['B', 'C']);
  expect(stage.select(1)).toBe('B');
  stage.roster(['D', 'C']);
  stage.load('D');
  expect(stage.select(1)).toBe('D');
  expect(stage.select(2)).toBe('C');
});

test('a reconnect starts at the known successor even when the old slot is filled', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C']);
  for (const id of ['A', 'B', 'C']) stage.load(id);
  expect(stage.select(1)).toBe('B');

  stage.roster(['A', 'D', 'C'], null, true);
  stage.load('D');
  expect(stage.select(1)).toBe('C');
  expect(stage.select(2)).toBe('A');
});

test('repeating a reconnect snapshot preserves the next Character', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C']);
  for (const id of ['A', 'B', 'C']) stage.load(id);
  expect(stage.select(1)).toBe('B');

  stage.roster(['D', 'C'], null, true);
  stage.roster(['D', 'C'], null, true);
  stage.load('D');
  expect(stage.select(1)).toBe('C');
  expect(stage.select(2)).toBe('D');
});

test('a reconnect preserves the next Character after a live departure on the same cue', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C', 'D']);
  for (const id of ['A', 'B', 'C', 'D']) stage.load(id);
  expect(stage.select(1)).toBe('B');

  stage.roster(['A', 'C', 'D']);
  stage.roster(['A', 'C', 'D'], null, true);
  expect(stage.select(1)).toBe('C');
  expect(stage.select(2)).toBe('D');
});

test('a reconnect starts the search at the first former successor that remains', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C', 'D', 'E']);
  for (const id of ['A', 'B', 'C', 'D', 'E']) stage.load(id);
  expect(stage.select(2)).toBe('C');

  stage.roster(['B', 'X', 'E'], null, true);
  stage.load('X');
  expect(stage.select(2)).toBe('E');
  expect(stage.select(3)).toBe('B');
});

test('a reconnect searches forward when the former successor is still loading', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C', 'E']);
  for (const id of ['A', 'B', 'E']) stage.load(id);
  expect(stage.select(1)).toBe('B');

  stage.roster(['D', 'C', 'E'], null, true);
  stage.load('D');
  expect(stage.select(1)).toBe('E');
  expect(stage.select(2)).toBe('D');
});

test('a reconnect keeps the Spotlight hidden when no Rig is ready', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C']);
  stage.load('B');
  expect(stage.select(0)).toBe('B');

  stage.roster(['D', 'C'], null, true);
  expect(stage.select(0)).toBeNull();
  expect(stage.select(1)).toBeNull();
});

test('a reconnect preserves the next Character while both Rigs load on the same cue', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C']);
  stage.load('B');
  expect(stage.select(0)).toBe('B');

  stage.roster(['D', 'C'], null, true);
  expect(stage.select(0)).toBeNull();
  expect(stage.select(0)).toBeNull();

  stage.load('D');
  stage.load('C');
  expect(stage.select(0)).toBe('C');
  expect(stage.select(1)).toBe('D');
});

test('a later snapshot keeps the search at the beginning while Rigs load', () => {
  const stage = setup();
  stage.roster(['A', 'B']);
  stage.load('B');
  expect(stage.select(0)).toBe('B');

  stage.roster(['A', 'D'], null, true);
  expect(stage.select(0)).toBeNull();
  stage.roster(['X', 'D'], null, true);
  expect(stage.select(0)).toBeNull();

  stage.load('X');
  stage.load('D');
  expect(stage.select(0)).toBe('X');
  expect(stage.select(1)).toBe('D');
});

test('changing tracks resets automatic Spotlight selection', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C']);
  stage.load('B');
  stage.load('C');
  expect(stage.select(0)).toBe('B');
  stage.load('A');
  expect(stage.select(0)).toBe('B');
  expect(stage.select(0, performanceTracks.twinkle_slow)).toBe('A');
});

test('stopping playback resets the automatic selection and keeps the Host selection', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C'], 'C');
  stage.load('B');
  stage.load('C');
  expect(stage.select(0)).toBe('C');

  stage.load('A');
  stage.roster(['A', 'B', 'C']);
  expect(stage.select(0)).toBe('B');

  stage.roster(['A', 'B', 'C'], 'C');
  expect(stage.select(null)).toBe('C');
  stage.roster(['A', 'B', 'C']);
  expect(stage.select(0)).toBe('A');
});

test('returning to an earlier turn resets automatic Spotlight selection', () => {
  const stage = setup();
  stage.roster(['A', 'B', 'C']);
  for (const id of ['A', 'B', 'C']) stage.load(id);
  expect(stage.select(1)).toBe('B');
  expect(stage.select(0)).toBe('A');
});
