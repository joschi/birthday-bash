import type { Rig } from '../../src/characterDeformer';

// Joint positions match upright.jpg in tests/fixtures/pose.
export const humanoidRig: Rig = {
  bones: [
    { name: 'nose', parent: 5, position: [170, 187] },
    { name: 'left_eye', parent: 0, position: [217, 75] },
    { name: 'right_eye', parent: 0, position: [135, 136] },
    { name: 'left_ear', parent: 1, position: [236, 190] },
    { name: 'right_ear', parent: 2, position: [89, 178] },
    { name: 'left_shoulder', parent: 11, position: [190, 257] },
    { name: 'right_shoulder', parent: 12, position: [140, 257] },
    { name: 'left_elbow', parent: 5, position: [236, 273] },
    { name: 'right_elbow', parent: 6, position: [106, 277] },
    { name: 'left_wrist', parent: 7, position: [273, 277] },
    { name: 'right_wrist', parent: 8, position: [73, 306] },
    { name: 'left_hip', parent: null, position: [190, 340] },
    { name: 'right_hip', parent: 11, position: [140, 336] },
    { name: 'left_knee', parent: 11, position: [186, 386] },
    { name: 'right_knee', parent: 12, position: [131, 378] },
    { name: 'left_ankle', parent: 13, position: [160, 432] },
    { name: 'right_ankle', parent: 14, position: [98, 411] },
  ],
  mesh: {
    vertices: [
      [140, 257],
      [150, 340],
      [190, 340],
      [190, 257],
      [200, 264],
      [273, 288],
      [270, 269],
    ],
    triangles: [
      [0, 1, 2],
      [0, 2, 3],
      [4, 5, 6],
    ],
    layers: [2, 2, 5],
    skin: [
      { joints: [6, 5], weights: [1, 0] },
      { joints: [11, 12], weights: [0.2, 0.8] },
      { joints: [11, 5], weights: [1, 0] },
      { joints: [5, 6], weights: [1, 0] },
      { joints: [5, 7], weights: [0.9, 0.1] },
      { joints: [7, 9], weights: [0, 1] },
      { joints: [7, 9], weights: [0.1, 0.9] },
    ],
  },
};
