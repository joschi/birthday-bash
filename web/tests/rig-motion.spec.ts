import { expect, test } from '@playwright/test';
import type { BvhMotion } from '../src/bvhMotion';
import type { RigBone } from '../src/characterDeformer';
import { performanceTracks } from '../src/performanceTrack';
import { createRigMotion } from '../src/rigMotion';
import { humanoidRig } from './fixtures/humanoid-rig';

const playback = { track: performanceTracks.dance, beat: 0.25, amplitude: 0.5 };

function clip(joint: string, angle: number, duration = 2): BvhMotion {
  return {
    duration,
    addTurns(_time, strength, bones, turns) {
      const index = bones.findIndex(({ name }) => name === joint);
      turns[index] = angle * strength;
    },
  };
}

test('a Humanoid Rig blends into walking and returns to the Show Mode pose', () => {
  const sample = createRigMotion('humanoid', humanoidRig, 450, 0);
  const clips = { dance: clip('left_knee', -0.8) };
  const knee = humanoidRig.bones.findIndex(({ name }) => name === 'left_knee');
  const now = 92;

  const dancing = sample(now, 0, clips, playback).pose[knee].angle;
  const blending = sample(now, 0, clips, playback, {
    strength: 0.5,
    direction: 1,
  }).pose[knee].angle;
  const walking = sample(now, 0, clips, playback, {
    strength: 1,
    direction: 1,
  }).pose[knee].angle;

  expect(dancing).toBeCloseTo(-0.8);
  expect(walking).toBeGreaterThan(0);
  expect(blending).toBeCloseTo((dancing + walking) / 2);
  expect(sample(now, 0, clips, playback).pose[knee].angle).toBeCloseTo(dancing);
});

test('a Humanoid Rig uses idle and wave motion until the Show Mode clip loads', () => {
  const sample = createRigMotion('humanoid', humanoidRig, 450, 0);
  const idle = clip('left_elbow', 1);
  const wave = clip('left_wrist', 1);
  const dance = clip('left_elbow', -0.8);
  const elbow = humanoidRig.bones.findIndex(
    ({ name }) => name === 'left_elbow',
  );
  const wrist = humanoidRig.bones.findIndex(
    ({ name }) => name === 'left_wrist',
  );
  const now = 4000;

  const fallback = sample(now, 0, { idle, wave }, playback);
  expect(fallback.pose[elbow].angle).toBeCloseTo(0.35);
  expect(fallback.pose[wrist].angle).toBeCloseTo(0.8);

  const loaded = sample(now, 0, { idle, wave, dance }, playback);
  expect(loaded.pose[elbow].angle).toBeCloseTo(-0.8);
  expect(loaded.pose[wrist].angle).toBeCloseTo(-0.8);
});

test('a Four-Leg Rig steps in diagonal pairs and reverses with travel', () => {
  const bones: RigBone[] = [{ name: 'root', parent: null, position: [50, 25] }];
  for (const leg of [1, 2, 3, 4]) {
    const x = leg * 20;
    bones.push({ name: `leg_${leg}_knee`, parent: 0, position: [x, 65] });
  }
  const sample = createRigMotion('four_leg', { bones }, 100, 0);
  const now = 92;
  const forward = sample(now, 0, {}, playback, { strength: 1, direction: 1 })
    .pose.slice(1)
    .map(({ angle }) => angle);
  expect(forward[0]).toBeGreaterThan(0);
  expect(forward[1]).toBeCloseTo(-forward[0]);
  expect(forward[2]).toBeCloseTo(forward[1]);
  expect(forward[3]).toBeCloseTo(forward[0]);

  const reverse = sample(now, 0, {}, playback, { strength: 1, direction: -1 });
  for (const [index, angle] of forward.entries())
    expect(reverse.pose[index + 1].angle).toBeCloseTo(-angle);
});

test('a Winged Rig moves its wings and gains lift during travel', () => {
  const bones: RigBone[] = [
    { name: 'root', parent: null, position: [50, 50] },
    { name: 'left_wing_elbow', parent: 0, position: [25, 50] },
    { name: 'right_wing_elbow', parent: 0, position: [75, 50] },
    { name: 'left_wing_tip', parent: 1, position: [5, 50] },
    { name: 'right_wing_tip', parent: 2, position: [95, 50] },
  ];
  const sample = createRigMotion('winged', { bones }, 100, 0);
  const now = 92;
  const onStage = sample(now, 0, {}, playback);
  const wingAngle = onStage.pose[1].angle;
  expect(wingAngle).toBeGreaterThan(0);
  expect(onStage.lift).toBe(0);

  const flying = sample(now, 0, {}, playback, { strength: 1, direction: 1 });
  expect(flying.lift).toBeGreaterThan(0);
  expect(flying.pose[1].angle).toBeGreaterThan(wingAngle);
  expect(flying.pose[2].angle).toBeCloseTo(-flying.pose[1].angle);
  expect(flying.pose[4].angle).toBeCloseTo(-flying.pose[3].angle);
  expect(sample(now, 0, {}, playback).lift).toBe(0);
});

test('a Wobble Rig stretches, tilts during travel, and returns upright', () => {
  const bones: RigBone[] = [
    { name: 'root', parent: null, position: [50, 95] },
    { name: 'torso', parent: 0, position: [50, 50] },
    { name: 'head', parent: 1, position: [50, 15] },
  ];
  const sample = createRigMotion('wobble', { bones }, 100, 0);
  const resting = sample(92, 0, {}, null);
  const frame = sample(92, 0, {}, playback, { strength: 1, direction: 1 });

  expect(frame.shape?.tilt).toBeLessThan(0);
  expect(frame.shape?.scaleX).toBeLessThan(1);
  expect(frame.shape?.scaleY).toBeGreaterThan(1);
  expect(frame.pose[2].x).toBeGreaterThan(bones[2].position[0]);
  expect(frame).toBe(resting);

  const tilt = frame.shape?.tilt ?? 0;
  const reverse = sample(92, 0, {}, playback, { strength: 1, direction: -1 });
  expect(reverse.shape?.tilt).toBeCloseTo(-tilt);
  expect(sample(92, 0, {}, playback).shape?.tilt).toBeCloseTo(0);
});
