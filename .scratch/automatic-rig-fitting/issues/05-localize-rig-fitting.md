# Put Rig fitting rules in one module

Status: ready-for-agent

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

- [ ] Fit one Drawing with a confident torso and weak limbs in both modes.
  Check the selected Rig type and the uncertain joints.
- [ ] Supply confident joints outside the cutout. Check that they do not
  produce an automatic Humanoid Rig.
- [ ] Check that the Four-Leg and Winged presets work for a new Character
  and are rejected by the original fit.
- [ ] Move a joint by hand. Check that the Rig uses the new position and
  the preview no longer marks the joint as uncertain.
- [ ] Run the existing request checks for direct uploads, omitted settings,
  replacement publication, and saved Rig compatibility.

## Comments
