import { expect, test } from '@playwright/test';
import { createStageTravel } from '../src/stageTravel';
import type { Character } from '../src/types';

function character(id: string, slot: number): Character {
  return {
    id,
    slot,
    name: id,
    rig_type: 'wobble',
    rig_url: `/${id}/rig.json`,
    texture_url: `/${id}/texture.png`,
  };
}

test('a reconnect places the current Characters immediately', () => {
  const travel = createStageTravel();
  const first = character('First', 0);
  const second = character('Second', 1);
  travel.setRoster([first], 0, 'snapshot');
  travel.reportRig(first.id, 'loaded', 0);
  travel.setRoster([first, second], 100, 'update');
  travel.reportRig(second.id, 'loaded', 100);
  travel.advance(350);

  expect(travel.placement(first.id)?.position.x).toBeLessThan(0.5);

  travel.setRoster([{ ...second, slot: 0 }], 350, 'snapshot');
  expect(travel.placement(first.id)).toBeUndefined();
  expect(travel.placement(second.id)?.position.x).toBe(0.5);
});

test('a replacement waits for its Rig and both Characters travel together', () => {
  const travel = createStageTravel();
  const outgoing = character('Outgoing', 0);
  const incoming = character('Incoming', 0);
  travel.setRoster([outgoing], 0, 'snapshot');
  travel.reportRig(outgoing.id, 'loaded', 0);
  travel.setRoster([incoming], 100, 'update');
  travel.advance(2000);

  expect(travel.placement(outgoing.id)?.position.x).toBe(0.5);
  expect(travel.placement(incoming.id)?.ready).toBe(false);

  travel.reportRig(incoming.id, 'loaded', 2000);
  const entrance = travel.placement(incoming.id)?.position.x ?? 1;
  travel.advance(2016);
  expect(travel.placement(outgoing.id)?.position.x).toBeGreaterThan(0.5);
  expect(entrance).toBeGreaterThan(1);
  expect(travel.placement(incoming.id)?.position.x).toBeLessThan(entrance);

  travel.advance(3000);
  expect(travel.placement(outgoing.id)).toBeUndefined();
  expect(travel.placement(incoming.id)?.position.x).toBe(0.5);
});

test('the outgoing Character leaves when the replacement Rig fails', () => {
  const travel = createStageTravel();
  const outgoing = character('Outgoing', 0);
  const incoming = character('Incoming', 0);
  travel.setRoster([outgoing], 0, 'snapshot');
  travel.reportRig(outgoing.id, 'loaded', 0);
  travel.setRoster([incoming], 100, 'update');
  travel.reportRig(incoming.id, 'failed', 150);
  travel.advance(1200);

  expect(travel.placement(outgoing.id)).toBeUndefined();
  expect(travel.placement(incoming.id)?.ready).toBe(false);
});

test('a roster change redirects travel from the last displayed position', () => {
  const travel = createStageTravel();
  const first = character('First', 0);
  const second = character('Second', 1);
  travel.setRoster([first], 0, 'snapshot');
  travel.reportRig(first.id, 'loaded', 0);
  travel.setRoster([first, second], 100, 'update');
  travel.reportRig(second.id, 'loaded', 100);
  travel.advance(350);
  const lastX = travel.placement(first.id)?.position.x ?? 0.5;
  expect(lastX).toBeLessThan(0.5);

  travel.setRoster([first], 360, 'update');
  travel.advance(360);
  expect(travel.placement(first.id)?.position.x).toBe(lastX);
  travel.advance(610);
  expect(travel.placement(first.id)?.position.x).toBeGreaterThan(lastX);
});
