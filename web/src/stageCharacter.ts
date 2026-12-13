import * as THREE from 'three';
import type { Character } from './types';

interface WobbleRig {
  bones: { position: [number, number] }[];
  mesh: {
    vertices: [number, number][];
    triangles: [number, number, number][];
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

  const [root, torso, head] = rig.bones;
  const [center, base] = root.position;
  const height = texture.image.height - 2;
  const rest = rig.mesh.vertices.map(([x, y]) => [
    (x - center) / height,
    (base - y) / height,
  ]);
  const positions = new THREE.Float32BufferAttribute(
    rest.flatMap(([x, y]) => [x, y, 0]),
    3,
  ).setUsage(THREE.DynamicDrawUsage);
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', positions);
  const uv = rig.mesh.vertices.flatMap(([x, y]) => [
    x / texture.image.width,
    1 - y / texture.image.height,
  ]);
  geometry.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
  geometry.setIndex(rig.mesh.triangles.flatMap(([a, b, c]) => [a, c, b]));

  const material = new THREE.MeshBasicMaterial({
    map: texture,
    alphaTest: 0.5,
  });
  const mesh = new THREE.Mesh(geometry, material);
  mesh.frustumCulled = false;
  const group = new THREE.Group();
  group.add(mesh);
  const label = document.createElement('span');
  label.className = 'stage-nameplate';
  label.textContent = character.name;

  const born = performance.now();
  const torsoY = (base - torso.position[1]) / height;
  const headY = (base - head.position[1]) / height;
  return {
    group,
    label,
    animate(now: number, slot: number) {
      const elapsed = (now - born) / 1000;
      const phase = now / 420 + slot * 1.7;
      const stretch = Math.sin(phase) * 0.065;
      const pop = Math.max(0, 1 - elapsed / 0.55);
      mesh.position.y = 0.11 * (1 + Math.sin(phase)) + pop * pop * 0.7;
      mesh.scale.set(1 - stretch, 1 + stretch + pop * 0.15, 1);
      const sway = Math.sin(phase * 0.7) * 0.08;
      for (let i = 0; i < rest.length; i++) {
        const [x, y] = rest[i];
        const bend =
          y < torsoY
            ? (0.3 * y) / torsoY
            : 0.3 + (0.7 * (y - torsoY)) / (headY - torsoY);
        positions.setX(i, x + sway * bend);
      }
      positions.needsUpdate = true;
    },
    dispose() {
      group.removeFromParent();
      label.remove();
      geometry.dispose();
      material.dispose();
      texture.dispose();
    },
  };
}

export type StageCharacter = Awaited<ReturnType<typeof loadStageCharacter>>;
