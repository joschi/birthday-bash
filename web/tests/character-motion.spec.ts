import { DataTexture, Group, Vector3 } from 'three';
import { parseBvhMotion, retargetPose } from '../src/bvhMotion';
import { GpuLbsDeformer, type JointPose } from '../src/characterDeformer';
import { expect, test } from './fixtures/stage.mjs';

const arm = [
  { name: 'left_wrist', parent: 2, position: [8, 0] },
  { name: 'left_shoulder', parent: null, position: [0, 0] },
  { name: 'left_elbow', parent: 1, position: [5, 0] },
] as const;

test('retargeting keeps each Drawing limb length through a turn', () => {
  const pose: JointPose[] = arm.map(() => ({ x: 0, y: 0, angle: 0 }));
  retargetPose(arm, [0, 0, Math.PI / 2], pose);

  expect(pose[2].x).toBeCloseTo(0);
  expect(pose[2].y).toBeCloseTo(5);
  expect(pose[0].x).toBeCloseTo(3);
  expect(pose[0].y).toBeCloseTo(5);
});

for (const name of ['wave', 'idle', 'dance'] as const) {
  test(`the ${name} BVH loop turns the arm and returns to its start pose`, async ({
    request,
  }) => {
    const response = await request.get(`/assets/motion/${name}.bvh`);
    expect(response.ok()).toBe(true);
    const motion = parseBvhMotion(await response.text(), name !== 'wave');
    const sample = (time: number) => {
      const turns: number[] = [];
      motion.addTurns(time, 1, arm, turns);
      return turns;
    };
    expect(sample(0)[0]).toBeCloseTo(0);
    const turns = Array.from({ length: 10 }, (_, frame) =>
      sample((motion.duration * frame) / 10),
    );
    expect(turns.every((frame) => Number.isFinite(frame[0]))).toBe(true);
    expect(turns.some((frame) => Math.abs(frame[0]) > 0.1)).toBe(true);
    expect(sample(motion.duration)).toEqual(sample(0));
    if (name === 'wave') {
      // The authored wave passes 180 degrees at 0.6 seconds.
      expect(sample(0.6)[0]).toBeCloseTo((191 * Math.PI) / 180, 2);
    }
  });
}

test('the deformer draws in the bind pose and releases the Rig resources once', () => {
  const texture = new DataTexture(new Uint8Array(100 * 100 * 4), 100, 100);
  const deformer = new GpuLbsDeformer();
  const mesh = deformer.init(
    {
      bones: [...arm],
      mesh: {
        vertices: [
          [5, 0],
          [8, 0],
          [8, 2],
        ],
        triangles: [[0, 1, 2]],
        skin: [
          { joints: [2, 0], weights: [1, 0] },
          { joints: [0, 2], weights: [1, 0] },
          { joints: [0, 2], weights: [1, 0] },
        ],
        layers: [1],
      },
    },
    texture,
  );
  const stage = new Group();
  stage.add(mesh);
  mesh.updateMatrixWorld(true);
  const position = new Vector3().fromBufferAttribute(
    mesh.geometry.attributes.position,
    0,
  );
  const vertex = mesh.applyBoneTransform(0, position.clone());
  expect(vertex.distanceTo(position)).toBeCloseTo(0);

  const pose: JointPose[] = arm.map(() => ({ x: 0, y: 0, angle: 0 }));
  retargetPose(arm, [0, 0, Math.PI / 2], pose);
  deformer.updatePose(pose);
  mesh.updateMatrixWorld(true);
  mesh.applyBoneTransform(0, vertex.copy(position));
  expect((vertex.x - position.x) * 98).toBeCloseTo(-5);
  expect((vertex.y - position.y) * 98).toBeCloseTo(5);

  const boneTexture = mesh.skeleton.computeBoneTexture().boneTexture;
  const released: string[] = [];
  boneTexture?.addEventListener('dispose', () => released.push('skeleton'));
  mesh.geometry.addEventListener('dispose', () => released.push('geometry'));
  mesh.material.addEventListener('dispose', () => released.push('material'));
  texture.addEventListener('dispose', () => released.push('texture'));
  deformer.dispose();
  deformer.dispose();
  expect(stage.children).toEqual([]);
  expect(released.sort()).toEqual([
    'geometry',
    'material',
    'skeleton',
    'texture',
  ]);
});
