# 02: Compare local fitting methods for animal Rigs

**What to build:** Record a repeatable comparison of candidate methods for the Four-Leg Rig and Winged Rig. Use the results to decide whether to add an animal pose model.

**Blocked by:** None (can start immediately).

**Status:** resolved

- [x] Run each method locally on the same Drawings. Include a side-view dog or cat, a long-necked giraffe, a mirrored side view, a front-view bird or bat with spread wings, and a front-view penguin with flippers down.
- [x] Include Drawings with a hidden limb and with touching limbs. For each Drawing and method, record the joint positions, which joints need correction, and which joints the preview should mark as uncertain.
- [x] Record the selected method for each preset and the reason for the animal pose model decision. Record how to repeat the comparison and where to find the reference Drawings.

## Comments

- Added the [comparison and method decision](../animal-fit-comparison.md) in `faa37d1`.
- `python3 scripts/pose/compare-animal-fit.py` compared both methods on seven generated digital Drawings. Silhouette scans reduced mean joint error on all seven, kept all unambiguous joints within 14 pixels of their labels, and flagged the expected joints in both uncertain cases.
- Both presets use local silhouette scans. This comparison covered generated Drawings.
