import * as THREE from 'three';

export interface JointPose {
  x: number;
  y: number;
  angle: number;
}

export interface RigBone {
  name: string;
  parent: number | null;
  position: readonly [number, number];
}

export interface Rig {
  bones: RigBone[];
  narrow_torso?: boolean;
  mesh: {
    vertices: [number, number][];
    triangles: [number, number, number][];
    skin?: { joints: [number, number]; weights: [number, number] }[];
    layers?: number[];
  };
}

export function createRestPose(bones: readonly RigBone[]): JointPose[] {
  return bones.map(({ position: [x, y] }) => ({ x, y: -y, angle: 0 }));
}

export interface CharacterDeformer {
  init(rig: Rig, texture: THREE.Texture): THREE.Object3D;
  updatePose(pose: readonly JointPose[]): void;
  dispose(): void;
}

export class GpuLbsDeformer implements CharacterDeformer {
  private mesh?: THREE.SkinnedMesh<
    THREE.BufferGeometry,
    THREE.MeshBasicMaterial
  >;
  private rig?: Rig;
  private height = 1;
  private center = 0;
  private textureBottom = 0;

  init(rig: Rig, texture: THREE.Texture) {
    if (this.mesh)
      throw new Error('Dispose the current Rig before initialization');
    const { width, height } = texture;
    this.height = height - 2;
    this.center = width / 2;
    this.textureBottom = height - 1;
    this.rig = rig;

    const bones = rig.bones.map(({ name }) => {
      const bone = new THREE.Bone();
      bone.name = name;
      return bone;
    });
    const geometry = new THREE.BufferGeometry();
    const material = new THREE.MeshBasicMaterial({
      map: texture,
      alphaTest: 0.5,
    });
    const mesh = new THREE.SkinnedMesh(geometry, material);
    this.mesh = mesh;
    mesh.skeleton = new THREE.Skeleton(bones);
    rig.bones.forEach(({ parent }, index) => {
      (parent === null ? mesh : bones[parent]).add(bones[index]);
    });
    this.updatePose(createRestPose(rig.bones));
    mesh.bind(mesh.skeleton);
    mesh.frustumCulled = false;

    const positions: number[] = [];
    const uv: number[] = [];
    const joints: number[] = [];
    const weights: number[] = [];
    const indices: number[] = [];
    const byLayer = new Map<number, Map<number, number>>();
    for (const [face, [a, b, c]] of rig.mesh.triangles.entries()) {
      const layer = rig.mesh.layers?.[face] ?? 0;
      let layerVertices = byLayer.get(layer);
      if (!layerVertices) {
        layerVertices = new Map();
        byLayer.set(layer, layerVertices);
      }

      for (const vertex of [a, c, b]) {
        let index = layerVertices.get(vertex);
        if (index === undefined) {
          index = positions.length / 3;
          layerVertices.set(vertex, index);
          const [x, y] = rig.mesh.vertices[vertex];
          const skin = rig.mesh.skin?.[vertex] ?? wobbleSkin(rig, y);
          positions.push(
            (x - this.center) / this.height,
            (this.textureBottom - y) / this.height,
            layer * 0.001,
          );
          uv.push(x / width, 1 - y / height);
          joints.push(...skin.joints, 0, 0);
          weights.push(...skin.weights, 0, 0);
        }
        indices.push(index);
      }
    }
    geometry.setAttribute(
      'position',
      new THREE.Float32BufferAttribute(positions, 3),
    );
    geometry.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
    geometry.setAttribute(
      'skinIndex',
      new THREE.Uint16BufferAttribute(joints, 4),
    );
    geometry.setAttribute(
      'skinWeight',
      new THREE.Float32BufferAttribute(weights, 4),
    );
    geometry.setIndex(indices);
    return mesh;
  }

  updatePose(pose: readonly JointPose[]) {
    const mesh = this.mesh;
    this.rig?.bones.forEach(({ parent }, index) => {
      const bone = mesh?.skeleton.bones[index];
      if (!bone) return;
      const { x, y, angle } = pose[index];
      if (parent === null) {
        bone.position.set(
          (x - this.center) / this.height,
          (y + this.textureBottom) / this.height,
          0,
        );
        bone.rotation.z = angle;
      } else {
        const parentPose = pose[parent];
        const dx = (x - parentPose.x) / this.height;
        const dy = (y - parentPose.y) / this.height;
        const cos = Math.cos(parentPose.angle);
        const sin = Math.sin(parentPose.angle);
        bone.position.set(dx * cos + dy * sin, dy * cos - dx * sin, 0);
        bone.rotation.z = angle - parentPose.angle;
      }
    });
  }

  dispose() {
    const mesh = this.mesh;
    if (!mesh) return;
    this.mesh = undefined;
    this.rig = undefined;
    mesh.removeFromParent();
    mesh.skeleton.dispose();
    mesh.geometry.dispose();
    mesh.material.map?.dispose();
    mesh.material.dispose();
  }
}

function wobbleSkin(rig: Rig, y: number) {
  const rootY = rig.bones[0].position[1];
  const height = rootY - y;
  const torso = rootY - rig.bones[1].position[1];
  const head = rootY - rig.bones[2].position[1];
  const lower = height < torso ? 0 : 1;
  const [low, high] = lower === 0 ? [0, torso] : [torso, head];
  const weight = THREE.MathUtils.clamp((height - low) / (high - low), 0, 1);
  return { joints: [lower, lower + 1], weights: [1 - weight, weight] };
}
