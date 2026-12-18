import { AnimationMixer, type Bone, Vector3 } from 'three';
import { BVHLoader } from 'three/addons/loaders/BVHLoader.js';
import type { JointPose, RigBone } from './characterDeformer';

type Turns = (number | undefined)[];

/** Move each joint by the Rig's rest vector, turned in the Stage plane. */
export function retargetPose(
  bones: readonly RigBone[],
  turns: readonly (number | undefined)[],
  pose: JointPose[],
) {
  function place(index: number) {
    const {
      parent,
      position: [x, y],
    } = bones[index];
    const target = pose[index];
    if (parent === null) {
      target.x = x;
      target.y = -y;
      target.angle = 0;
      return;
    }
    const base = pose[parent];
    if (Number.isNaN(base.angle)) place(parent);
    const [px, py] = bones[parent].position;
    const angle = turns[index] ?? base.angle;
    const cos = Math.cos(angle);
    const sin = Math.sin(angle);
    target.x = base.x + (x - px) * cos - (py - y) * sin;
    target.y = base.y + (x - px) * sin + (py - y) * cos;
    target.angle = angle;
  }

  for (const joint of pose) joint.angle = Number.NaN;
  bones.forEach((_, index) => {
    if (Number.isNaN(pose[index].angle)) place(index);
  });
}

export function createNarrowTorsoMotion(bones: readonly RigBone[]) {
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

// Each vector ends at the joint whose rest offset it turns.
const sourceSegments: Record<string, readonly [string, string]> = {
  nose: ['LeftArm', 'Head'],
  left_shoulder: ['LeftUpLeg', 'LeftArm'],
  right_shoulder: ['RightUpLeg', 'RightArm'],
  left_elbow: ['LeftArm', 'LeftForeArm'],
  right_elbow: ['RightArm', 'RightForeArm'],
  left_wrist: ['LeftForeArm', 'LeftHand'],
  right_wrist: ['RightForeArm', 'RightHand'],
  right_hip: ['LeftUpLeg', 'RightUpLeg'],
  left_knee: ['LeftUpLeg', 'LeftLeg'],
  right_knee: ['RightUpLeg', 'RightLeg'],
  left_ankle: ['LeftLeg', 'LeftFoot'],
  right_ankle: ['RightLeg', 'RightFoot'],
};

export interface BvhMotion {
  duration: number;
  addTurns(
    time: number,
    strength: number,
    bones: readonly RigBone[],
    turns: Turns,
  ): void;
}

const wrapAngle = (angle: number) =>
  Math.atan2(Math.sin(angle), Math.cos(angle));

export function parseBvhMotion(
  text: string,
  skipCalibration = false,
): BvhMotion {
  const { skeleton, clip } = new BVHLoader().parse(text);
  const root = skeleton.bones[0];
  const mixer = new AnimationMixer(root);
  const start = skipCalibration ? clip.tracks[0]?.times[1] : 0;
  if (
    start === undefined ||
    !Number.isFinite(clip.duration) ||
    clip.duration <= start
  ) {
    throw new Error('Invalid BVH duration');
  }
  const duration = clip.duration - start;
  const steps = Math.ceil(duration * 30);
  mixer.clipAction(clip).play();
  const sources = new Map(skeleton.bones.map((bone) => [bone.name, bone]));
  const segments = new Map<
    string,
    {
      first: Bone;
      last: Bone;
      previousAngle: number;
      turn: number;
      samples: Float32Array;
    }
  >();
  for (const [name, [from, to]] of Object.entries(sourceSegments)) {
    const first = sources.get(from);
    const last = sources.get(to);
    if (first && last) {
      segments.set(name, {
        first,
        last,
        previousAngle: 0,
        turn: 0,
        samples: new Float32Array(steps + 1),
      });
    }
  }
  if (!segments.size) throw new Error('Invalid BVH motion');

  const vector = new Vector3();
  const origin = new Vector3();
  for (let frame = 0; frame < steps; frame++) {
    mixer.setTime(start + (duration * frame) / steps);
    root.updateMatrixWorld(true);
    // Fade to the start pose so the clip can loop without a jump.
    const endFade = Math.min(1, (duration * (steps - frame)) / steps / 0.3);
    for (const segment of segments.values()) {
      vector
        .setFromMatrixPosition(segment.last.matrixWorld)
        .sub(origin.setFromMatrixPosition(segment.first.matrixWorld));
      const angle = Math.atan2(vector.y, vector.x);
      if (frame > 0) segment.turn += wrapAngle(angle - segment.previousAngle);
      segment.previousAngle = angle;

      // A vector that points toward the camera has no stable 2D angle.
      const projection =
        Math.hypot(vector.x, vector.y) / (vector.length() || 1);
      segment.samples[frame] =
        segment.turn * Math.min(1, projection * 3) * endFade;
    }
  }
  mixer.stopAllAction();
  mixer.uncacheRoot(root);
  skeleton.dispose();
  const samples = new Map(
    Array.from(segments, ([name, segment]) => [name, segment.samples]),
  );

  return {
    duration,
    addTurns(time, strength, bones, turns) {
      const remainder = time % duration;
      const frame =
        ((remainder < 0 ? remainder + duration : remainder) / duration) * steps;
      const index = Math.min(steps - 1, Math.floor(frame));
      bones.forEach(({ name }, joint) => {
        const track = samples.get(name);
        if (!track) return;
        const turn =
          track[index] + (track[index + 1] - track[index]) * (frame - index);
        turns[joint] = (turns[joint] ?? 0) + strength * turn;
      });
    },
  };
}

export type MotionName = 'idle' | 'wave' | 'dance' | 'cheer';
export async function loadBvhMotion(name: MotionName, signal: AbortSignal) {
  const response = await fetch(`/assets/motion/${name}.bvh`, { signal });
  if (!response.ok) throw new Error(`Could not load ${name} motion`);
  return parseBvhMotion(await response.text(), name !== 'wave');
}
