import { MathUtils } from 'three';
import { type BvhMotion, type MotionName, retargetPose } from './bvhMotion';
import {
  createRestPose,
  type JointPose,
  type Rig,
  type RigBone,
} from './characterDeformer';
import type { PerformanceFrame } from './performanceTrack';
import type { TravelPose } from './stageTravel';
import type { Character } from './types';

type Turns = (number | undefined)[];

interface RigMotionFrame {
  pose: readonly Readonly<JointPose>[];
  lift: number;
  shape?: Readonly<{ tilt: number; scaleX: number; scaleY: number }>;
}

export function createRigMotion(
  rigType: Character['rig_type'],
  rig: Pick<Rig, 'bones' | 'narrow_torso'>,
  height: number,
  born: number,
) {
  const pose = createRestPose(rig.bones);
  const turns: Turns = new Array(rig.bones.length);
  const travelTurns = turns.slice();
  const narrowTorso = rig.narrow_torso
    ? createNarrowTorsoMotion(rig.bones)
    : undefined;
  const joint = (name: string) =>
    rig.bones.findIndex((bone) => bone.name === name);
  const steppingJoints =
    rigType === 'four_leg'
      ? [1, 2, 3, 4].map((leg) => ({
          knee: joint(`leg_${leg}_knee`),
          foot: joint(`leg_${leg}_foot`),
          offset: leg === 1 || leg === 4 ? 0 : Math.PI,
        }))
      : [];
  const walkingLimbs = ['left', 'right'].map((side, index) => ({
    knee: joint(`${side}_knee`),
    ankle: joint(`${side}_ankle`),
    elbow: joint(`${side}_elbow`),
    offset: index * Math.PI,
  }));
  const placeSteps = (target: Turns, phase: number, direction: number) => {
    for (const { knee, foot, offset } of steppingJoints) {
      const cycle = phase + offset;
      const upper = 0.27 * Math.sin(cycle);
      if (knee >= 0) target[knee] = direction * upper;
      if (foot >= 0)
        target[foot] = direction * (upper - 0.4 * Math.max(0, Math.cos(cycle)));
    }
  };
  const blendTurns = (strength: number) => {
    for (let index = 0; index < turns.length; index++) {
      if (turns[index] !== undefined || travelTurns[index] !== undefined) {
        const from = turns[index] ?? 0;
        const to = travelTurns[index] ?? 0;
        const delta = Math.atan2(Math.sin(to - from), Math.cos(to - from));
        turns[index] = from + delta * strength;
      }
    }
  };

  const frame: RigMotionFrame = { pose, lift: 0 };
  const shape = { tilt: 0, scaleX: 1, scaleY: 1 };
  return function sample(
    now: number,
    slot: number,
    motion: Partial<Record<MotionName, BvhMotion>>,
    performance: PerformanceFrame | null,
    travel?: TravelPose,
  ): Readonly<RigMotionFrame> {
    const elapsed = Math.max(0, (now - born) / 1000);
    const phase = performance
      ? performance.beat * Math.PI * 2
      : now / 420 + slot * 1.7;
    const strength = travel?.strength ?? 0;
    const direction = travel?.direction ?? 1;
    const stepPhase = now * 0.017;
    const beatBounce = performance
      ? 0.08 * (1 + Math.cos(phase)) + 0.12 * performance.amplitude
      : 0;
    if (rigType === 'humanoid') {
      turns.fill(undefined);
      const clip =
        performance?.track.motion && motion[performance.track.motion];
      if (performance && clip) {
        const beatsPerCycle =
          performance.track.mode === 'rhyme_theater' ? 8 : 16;
        clip.addTurns(
          (performance.beat * clip.duration) / beatsPerCycle,
          1,
          rig.bones,
          turns,
        );
      } else {
        const time = elapsed + slot * 1.7;
        motion.idle?.addTurns(time, 0.35, rig.bones, turns);
        const waveTime = (time + 8) % 12;
        if (motion.wave && waveTime < motion.wave.duration) {
          motion.wave.addTurns(waveTime, 0.8, rig.bones, turns);
        }
      }
      if (strength > 0) {
        travelTurns.fill(undefined);
        for (const { knee, ankle, elbow, offset } of walkingLimbs) {
          const cycle = stepPhase + offset;
          const thigh = 0.5 * Math.sin(cycle);
          if (knee >= 0) travelTurns[knee] = direction * thigh;
          if (ankle >= 0)
            travelTurns[ankle] =
              direction * (thigh - 0.7 * Math.max(0, Math.cos(cycle)));
          if (elbow >= 0) travelTurns[elbow] = -direction * thigh * 0.7;
        }
        blendTurns(strength);
      }
      narrowTorso?.(turns);
      retargetPose(rig.bones, turns, pose);
      frame.lift = MathUtils.lerp(
        beatBounce,
        0.06 * Math.abs(Math.sin(stepPhase)),
        strength,
      );
    } else if (rigType === 'four_leg') {
      turns.fill(undefined);
      placeSteps(turns, phase / 2, 1);
      if (strength > 0) {
        travelTurns.fill(undefined);
        placeSteps(travelTurns, stepPhase, direction);
        blendTurns(strength);
      }
      retargetPose(rig.bones, turns, pose);
      frame.lift = strength * 0.05 * Math.abs(Math.sin(stepPhase));
    } else if (rigType === 'winged') {
      animateWinged(rig.bones, turns, phase);
      if (strength > 0) {
        animateWinged(rig.bones, travelTurns, stepPhase * 1.5);
        blendTurns(strength);
      }
      retargetPose(rig.bones, turns, pose);
      frame.lift = strength * (0.32 + 0.06 * Math.sin(stepPhase));
    } else {
      const stretch = Math.sin(phase) * 0.065;
      const sway = Math.sin(phase * 0.7) * 0.08 * height;
      pose[1].x = rig.bones[1].position[0] + sway * 0.3;
      pose[2].x = rig.bones[2].position[0] + sway;
      const bounce = performance ? beatBounce : 0.11 * (1 + Math.sin(phase));
      frame.lift = bounce * (1 - 0.75 * strength);
      shape.tilt = -direction * strength * 0.09;
      shape.scaleX = 1 - stretch;
      shape.scaleY = 1 + stretch;
      frame.shape = shape;
    }
    return frame;
  };
}

function createNarrowTorsoMotion(bones: readonly RigBone[]) {
  const index = (name: string) => bones.findIndex((bone) => bone.name === name);
  const leftShoulder = index('left_shoulder');
  const rightShoulder = index('right_shoulder');
  const rightHip = index('right_hip');
  const nose = index('nose');
  const limbs = ['left', 'right'].map((side) => ({
    elbow: index(`${side}_elbow`),
    wrist: index(`${side}_wrist`),
    knee: index(`${side}_knee`),
    ankle: index(`${side}_ankle`),
  }));

  function limitTurn(
    turns: Turns,
    joint: number,
    parent: number,
    limit: number,
  ) {
    // Keep the turn continuous as the BVH angle passes through a full rotation.
    const turn = parent + limit * Math.sin((turns[joint] ?? parent) - parent);
    turns[joint] = turn;
    return turn;
  }

  return (turns: Turns) => {
    // Both shoulders and hips attach to the same stroke.
    const torso =
      0.2 *
      (Math.sin(turns[leftShoulder] ?? 0) +
        Math.sin(turns[rightShoulder] ?? 0));
    turns[leftShoulder] = torso;
    turns[rightShoulder] = torso;
    turns[rightHip] = 0;
    limitTurn(turns, nose, torso, 0.4);
    for (const { elbow, wrist, knee, ankle } of limbs) {
      const arm = limitTurn(turns, elbow, torso, 0.95);
      limitTurn(turns, wrist, arm, 0.75);
      const leg = limitTurn(turns, knee, 0, 0.65);
      limitTurn(turns, ankle, leg, 0.65);
    }
  };
}

function animateWinged(bones: readonly RigBone[], turns: Turns, phase: number) {
  const stroke = 0.36 * Math.sin(phase / 2);
  const tip = 0.27 * Math.sin(phase / 2 - 0.45);
  bones.forEach(({ name }, index) => {
    switch (name) {
      case 'left_wing_elbow':
        turns[index] = stroke;
        break;
      case 'right_wing_elbow':
        turns[index] = -stroke;
        break;
      case 'left_wing_tip':
        turns[index] = stroke + tip;
        break;
      case 'right_wing_tip':
        turns[index] = -stroke - tip;
        break;
    }
  });
}
