import * as THREE from 'three';
import type { BvhMotion, MotionName } from './bvhMotion';
import {
  type CharacterDeformer,
  GpuLbsDeformer,
  type Rig,
} from './characterDeformer';
import type { PerformanceFrame } from './performanceTrack';
import { createRigMotion } from './rigMotion';
import type { TravelPose } from './stageTravel';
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
  const sampleMotion = createRigMotion(
    character.rig_type,
    rig,
    height,
    performance.now(),
  );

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
      const { pose, lift, shape } = sampleMotion(
        now,
        slot,
        motion,
        performance,
        travel,
      );
      mesh.position.y = lift;
      if (shape) {
        mesh.rotation.z = shape.tilt;
        mesh.scale.set(shape.scaleX, shape.scaleY, 1);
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
