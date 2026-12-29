# Put Rig motion in one module

Status: ready-for-agent

## What to build

- Give each Character a Rig motion sampler. Supply frame time, Stage
  order, available clips, playback state, and Stage travel state.
- Calculate the joint pose, lift, tilt, and scale in the sampler. Reuse
  pose and transform data between frames.
- Preserve the current motion of all four Rig types, including idle and
  wave motion while a Humanoid Rig's Show Mode clip loads. Preserve the
  narrow-torso correction after blending and the nameplate and spotlight
  behavior during [Stage travel](09-dynamic-stage-layout.md).
- Keep asset loading and rendering with the existing renderer and
  deformer.

## Acceptance checks

- [ ] At the Rig motion interface, start a Humanoid Rig in a Show Mode.
  Increase travel strength, then clear it. Check that the pose blends
  into walking and returns to the Show Mode pose.
- [ ] Supply idle and wave clips while the Show Mode clip is unavailable.
  Check that the Humanoid Rig uses the available clips.
- [ ] Check that a Four-Leg Rig steps in diagonal pairs and reverses the
  step when travel changes direction.
- [ ] Check that a Winged Rig moves its wings and gains lift during travel.
- [ ] Check that a Wobble Rig tilts in the travel direction, stretches
  during playback, and returns to an upright pose when travel ends.
- [ ] Run the existing browser tests for rendered motion and the
  ten-Character load test.

## Comments
