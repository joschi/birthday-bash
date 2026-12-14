import * as THREE from 'three';
import {
  type BvhMotion,
  type JointPose,
  type MotionName,
  retargetPose,
} from './bvhMotion';
import {
  type CharacterDeformer,
  GpuLbsDeformer,
  type Rig,
} from './characterDeformer';
import type { Character } from './types';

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
  const pose: JointPose[] = rig.bones.map(({ position: [x, y] }) => ({
    x,
    y: -y,
    angle: 0,
  }));
  const turns: (number | undefined)[] = new Array(rig.bones.length);

  return {
    group,
    label,
    aspect: texture.image.width / height,
    animate(
      now: number,
      slot: number,
      motion: Partial<Record<MotionName, BvhMotion>>,
      trackPlaying: boolean,
    ) {
      const elapsed = Math.max(0, (now - born) / 1000);
      const pop = Math.max(0, 1 - elapsed / 0.55);
      if (character.rig_type === 'humanoid') {
        turns.fill(undefined);
        if (trackPlaying && motion.dance) {
          motion.dance.addTurns(now / 1000, 1, rig.bones, turns);
        } else {
          const time = elapsed + slot * 1.7;
          motion.idle?.addTurns(time, 0.35, rig.bones, turns);
          const waveTime = (time + 8) % 12;
          if (motion.wave && waveTime < motion.wave.duration) {
            motion.wave.addTurns(waveTime, 0.8, rig.bones, turns);
          }
        }
        retargetPose(rig.bones, turns, pose);
        mesh.position.y = pop * pop * 0.7;
        mesh.scale.y = 1 + pop * 0.15;
      } else {
        const phase = now / 420 + slot * 1.7;
        const stretch = Math.sin(phase) * 0.065;
        const sway = Math.sin(phase * 0.7) * 0.08 * height;
        pose[1].x = rig.bones[1].position[0] + sway * 0.3;
        pose[2].x = rig.bones[2].position[0] + sway;
        mesh.position.y = 0.11 * (1 + Math.sin(phase)) + pop * pop * 0.7;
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
