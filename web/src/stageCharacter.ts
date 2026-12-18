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
import type { Character } from './types';
import { animateWinged } from './wingedMotion';

export async function loadStageCharacter(
  character: Character,
  signal: AbortSignal,
  enter: boolean,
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
  const narrowTorso = rig.narrow_torso
    ? createNarrowTorsoMotion(rig.bones)
    : undefined;
  const steppingJoints =
    character.rig_type === 'four_leg'
      ? [1, 2, 3, 4].map((leg) => ({
          knee: rig.bones.findIndex(({ name }) => name === `leg_${leg}_knee`),
          foot: rig.bones.findIndex(({ name }) => name === `leg_${leg}_foot`),
          offset: leg === 1 || leg === 4 ? 0 : Math.PI,
        }))
      : [];

  return {
    group,
    label,
    aspect: texture.image.width / height,
    animate(
      now: number,
      slot: number,
      motion: Partial<Record<MotionName, BvhMotion>>,
      performance: PerformanceFrame | null,
    ) {
      const elapsed = Math.max(0, (now - born) / 1000);
      const pop = enter ? Math.max(0, 1 - elapsed / 0.55) : 0;
      const phase = performance
        ? performance.beat * Math.PI * 2
        : now / 420 + slot * 1.7;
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
        narrowTorso?.(turns);
        retargetPose(rig.bones, turns, pose);
        mesh.position.y = beatBounce + pop * pop * 0.7;
        mesh.scale.y = 1 + pop * 0.15;
      } else if (character.rig_type === 'four_leg') {
        turns.fill(undefined);
        for (const { knee, foot, offset } of steppingJoints) {
          const cycle = phase / 2 + offset;
          const upper = 0.27 * Math.sin(cycle);
          if (knee >= 0) turns[knee] = upper;
          if (foot >= 0)
            turns[foot] = upper - 0.4 * Math.max(0, Math.cos(cycle));
        }
        retargetPose(rig.bones, turns, pose);
        mesh.position.y = pop * pop * 0.7;
      } else if (character.rig_type === 'winged') {
        animateWinged(rig.bones, turns, phase);
        retargetPose(rig.bones, turns, pose);
      } else {
        const stretch = Math.sin(phase) * 0.065;
        const sway = Math.sin(phase * 0.7) * 0.08 * height;
        pose[1].x = rig.bones[1].position[0] + sway * 0.3;
        pose[2].x = rig.bones[2].position[0] + sway;
        const bounce = performance ? beatBounce : 0.11 * (1 + Math.sin(phase));
        mesh.position.y = bounce + pop * pop * 0.7;
        mesh.scale.set(1 - stretch, 1 + stretch + pop * 0.15, 1);
      }
      deformer.updatePose(pose);
    },
    dispose() {
      group.removeFromParent();
      label.remove();
      deformer.dispose();
    },
  };
}

export type StageCharacter = Awaited<ReturnType<typeof loadStageCharacter>>;
