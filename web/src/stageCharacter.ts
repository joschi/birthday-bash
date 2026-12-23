import * as THREE from 'three';
import {
  type BvhMotion,
  createNarrowTorsoMotion,
  type MotionName,
  retargetPose,
} from './bvhMotion';
import {
  type CharacterDeformer,
  createRestPose,
  GpuLbsDeformer,
  type Rig,
} from './characterDeformer';
import type { PerformanceFrame } from './performanceTrack';
import type { TravelPose } from './stageLayout';
import type { Character } from './types';
import { animateWinged } from './wingedMotion';

export async function loadStageCharacter(
  character: Character,
  signal: AbortSignal,
  deformer: CharacterDeformer = new GpuLbsDeformer(),
) {
  const response = await fetch(character.rig_url, { signal });
  if (!response.ok) throw new Error('Could not load the Rig');
  const rig: Rig = await response.json();
  const texture = await new THREE.TextureLoader().loadAsync(
    character.texture_url,
  );
  if (signal.aborted) {
    texture.dispose();
    signal.throwIfAborted();
  }
  texture.colorSpace = THREE.SRGBColorSpace;

  const mesh = deformer.init(rig, texture);
  const group = new THREE.Group();
  group.add(mesh);
  const label = document.createElement('span');
  label.className = 'stage-nameplate';
  label.textContent = character.name;

  const height = texture.image.height - 2;
  const born = performance.now();
  const pose = createRestPose(rig.bones);
  const turns: (number | undefined)[] = new Array(rig.bones.length);
  const travelTurns = turns.slice();
  const narrowTorso = rig.narrow_torso
    ? createNarrowTorsoMotion(rig.bones)
    : undefined;
  const joint = (name: string) =>
    rig.bones.findIndex((bone) => bone.name === name);
  const steppingJoints =
    character.rig_type === 'four_leg'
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
  const placeSteps = (
    target: (number | undefined)[],
    phase: number,
    direction: number,
  ) => {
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

  return {
    group,
    label,
    aspect: texture.image.width / height,
    animate(
      now: number,
      slot: number,
      motion: Partial<Record<MotionName, BvhMotion>>,
      performance: PerformanceFrame | null,
      travel?: TravelPose,
    ) {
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
      if (character.rig_type === 'humanoid') {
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
        mesh.position.y = THREE.MathUtils.lerp(
          beatBounce,
          0.06 * Math.abs(Math.sin(stepPhase)),
          strength,
        );
      } else if (character.rig_type === 'four_leg') {
        turns.fill(undefined);
        placeSteps(turns, phase / 2, 1);
        if (strength > 0) {
          travelTurns.fill(undefined);
          placeSteps(travelTurns, stepPhase, direction);
          blendTurns(strength);
        }
        retargetPose(rig.bones, turns, pose);
        mesh.position.y = strength * 0.05 * Math.abs(Math.sin(stepPhase));
      } else if (character.rig_type === 'winged') {
        animateWinged(rig.bones, turns, phase);
        if (strength > 0) {
          animateWinged(rig.bones, travelTurns, stepPhase * 1.5);
          blendTurns(strength);
        }
        retargetPose(rig.bones, turns, pose);
        mesh.position.y = strength * (0.32 + 0.06 * Math.sin(stepPhase));
      } else {
        const stretch = Math.sin(phase) * 0.065;
        const sway = Math.sin(phase * 0.7) * 0.08 * height;
        pose[1].x = rig.bones[1].position[0] + sway * 0.3;
        pose[2].x = rig.bones[2].position[0] + sway;
        const bounce = performance ? beatBounce : 0.11 * (1 + Math.sin(phase));
        mesh.position.y = bounce * (1 - 0.75 * strength);
        mesh.rotation.z = -direction * strength * 0.09;
        mesh.scale.set(1 - stretch, 1 + stretch, 1);
      }
      deformer.updatePose(pose);
      return travel ? mesh.position.y : 0;
    },
    dispose() {
      group.removeFromParent();
      label.remove();
      deformer.dispose();
    },
  };
}

export type StageCharacter = Awaited<ReturnType<typeof loadStageCharacter>>;
