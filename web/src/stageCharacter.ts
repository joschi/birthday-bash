import * as THREE from 'three';
import type { Character } from './types';

interface RigBone {
  parent: number | null;
  position: [number, number];
}

interface WobbleRig {
  bones: [RigBone, RigBone, RigBone];
  mesh: {
    vertices: [number, number][];
    triangles: [number, number, number][];
  };
}

function createWobbleDeformer(rig: WobbleRig, texture: THREE.Texture) {
  const [center, base] = rig.bones[0].position;
  const height = texture.image.height - 2;
  const rest = rig.bones.map(({ position: [x, y] }) => [
    (x - center) / height,
    (base - y) / height,
  ]);
  const bones = rig.bones.map(({ parent }, index) => {
    const bone = new THREE.Bone();
    const [x, y] = rest[index];
    const [parentX, parentY] = parent === null ? [0, 0] : rest[parent];
    bone.position.set(x - parentX, y - parentY, 0);
    return bone;
  });
  rig.bones.forEach(({ parent }, index) => {
    if (parent !== null) bones[parent].add(bones[index]);
  });
  const [, torsoY] = rest[1];
  const [, headY] = rest[2];
  const positions: number[] = [];
  const uv: number[] = [];
  const indices: number[] = [];
  const weights: number[] = [];
  for (const [x, y] of rig.mesh.vertices) {
    const vertexY = (base - y) / height;
    const lowerBone = vertexY < torsoY ? 0 : 1;
    const [low, high] = lowerBone === 0 ? [0, torsoY] : [torsoY, headY];
    const weight = THREE.MathUtils.clamp((vertexY - low) / (high - low), 0, 1);
    positions.push((x - center) / height, vertexY, 0);
    uv.push(x / texture.image.width, 1 - y / texture.image.height);
    indices.push(lowerBone, lowerBone + 1, 0, 0);
    weights.push(1 - weight, weight, 0, 0);
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute(
    'position',
    new THREE.Float32BufferAttribute(positions, 3),
  );
  geometry.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
  geometry.setAttribute(
    'skinIndex',
    new THREE.Uint16BufferAttribute(indices, 4),
  );
  geometry.setAttribute(
    'skinWeight',
    new THREE.Float32BufferAttribute(weights, 4),
  );
  geometry.setIndex(rig.mesh.triangles.flatMap(([a, b, c]) => [a, c, b]));
  const material = new THREE.MeshBasicMaterial({
    map: texture,
    alphaTest: 0.5,
  });
  const mesh = new THREE.SkinnedMesh(geometry, material);
  mesh.add(bones[0]);
  const skeleton = new THREE.Skeleton(bones);
  mesh.bind(skeleton);
  mesh.frustumCulled = false;

  return {
    mesh,
    updatePose(sway: number) {
      bones[1].position.x = rest[1][0] - rest[0][0] + sway * 0.3;
      bones[2].position.x = rest[2][0] - rest[1][0] + sway * 0.7;
    },
    dispose() {
      skeleton.dispose();
      geometry.dispose();
      material.dispose();
    },
  };
}

export async function loadStageCharacter(
  character: Character,
  signal: AbortSignal,
) {
  const response = await fetch(character.rig_url, { signal });
  if (!response.ok) throw new Error('Could not load the Wobble Rig');
  const rig: WobbleRig = await response.json();
  const texture = await new THREE.TextureLoader().loadAsync(
    character.texture_url,
  );
  texture.colorSpace = THREE.SRGBColorSpace;

  const deformer = createWobbleDeformer(rig, texture);
  const group = new THREE.Group();
  group.add(deformer.mesh);
  const label = document.createElement('span');
  label.className = 'stage-nameplate';
  label.textContent = character.name;

  const born = performance.now();
  return {
    group,
    label,
    aspect: texture.image.width / (texture.image.height - 2),
    animate(now: number, slot: number) {
      const elapsed = (now - born) / 1000;
      const phase = now / 420 + slot * 1.7;
      const stretch = Math.sin(phase) * 0.065;
      const pop = Math.max(0, 1 - elapsed / 0.55);
      deformer.mesh.position.y = 0.11 * (1 + Math.sin(phase)) + pop * pop * 0.7;
      deformer.mesh.scale.set(1 - stretch, 1 + stretch + pop * 0.15, 1);
      deformer.updatePose(Math.sin(phase * 0.7) * 0.08);
    },
    dispose() {
      group.removeFromParent();
      label.remove();
      deformer.dispose();
      texture.dispose();
    },
  };
}

export type StageCharacter = Awaited<ReturnType<typeof loadStageCharacter>>;
