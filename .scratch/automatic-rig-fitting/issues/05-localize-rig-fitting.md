# Put Rig fitting rules in one module

Status: resolved

## What to build

- Give the Rig fitting module a normalized Drawing, the existing pose
  detector, and fitting settings. It returns the cutout and Rig data.
- Keep the pose checks before cutout extraction and inside the cutout.
  Give the fitting module control of Rig preset eligibility and joint
  placement.
- Use the new-Character fit for previews that explicitly request a new
  Character. Use the original fit for replacements, direct uploads,
  and previews that omit the update setting.
- Keep revision checks, file access, and publication with the existing
  handlers. Preserve saved Rigs and request and response formats.
  Follow the [automatic Rig fitting spec](../spec.md).

## Acceptance checks

- [x] Fit one Drawing with confident face and torso keypoints and low limb
  confidence. The original fit selects a Wobble Rig. The new-Character fit
  selects a Humanoid Rig, marks the left wrist as uncertain, and leaves
  the nose unmarked.
- [x] Supply confident joints outside the cutout. Check that they do not
  produce an automatic Humanoid Rig.
- [x] Check that the Four-Leg and Winged presets work for a new Character
  and are rejected by the original fit.
- [x] Move a joint by hand. Check that the Rig uses the new position and
  the preview no longer marks the joint as uncertain.
- [x] Run the existing request checks for direct uploads, omitted settings,
  replacement publication, and saved Rig compatibility.

## Comments

- Commit `c0a912b` puts fit mode, preset eligibility, both pose checks,
  and joint placement in the Rig fitting module.
- `make check-fast` passed, including four direct tests and 24 server tests.
  All 21 Chromium tests, the ten-Character load test, and mobile WebKit passed.
- All three server tests that use the installed ONNX model passed in separate
  processes. ONNX Runtime allows only one environment per process.
