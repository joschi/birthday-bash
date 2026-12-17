import type { RigBone } from './characterDeformer';

export function animateWinged(
  bones: readonly RigBone[],
  turns: (number | undefined)[],
  phase: number,
) {
  const stroke = 0.36 * Math.sin(phase / 2);
  const tip = 0.27 * Math.sin(phase / 2 - 0.45);
  bones.forEach(({ name }, index) => {
    switch (name) {
      case 'left_wing_elbow':
        turns[index] = stroke;
        break;
      case 'right_wing_elbow':
        turns[index] = -stroke;
        break;
      case 'left_wing_tip':
        turns[index] = stroke + tip;
        break;
      case 'right_wing_tip':
        turns[index] = -stroke - tip;
        break;
    }
  });
}
