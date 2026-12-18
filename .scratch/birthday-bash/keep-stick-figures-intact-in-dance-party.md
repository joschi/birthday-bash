# Keep stick figures intact in Dance Party

Type: bug
Status: ready-for-human

## Steps to reproduce

1. Upload the [stick figure Drawing](evidence/stick-figure-dance/drawing.jpg) from the Join page with the default settings.
2. Send the new Character to the Stage.
3. Start Dance Party from the Host console. Watch one full dance loop and the start of the next loop.

## Actual result

The [Stage screenshot](evidence/stick-figure-dance/stage-distortion.png) shows a break at the chin and gaps along the body. The reporter also observed stiff motion.

An offline upload with the real pose model produced a Humanoid Rig. The model placed the shoulder and hip joints to either side of the single torso line.

## Acceptance criteria

- [x] With the default upload settings, the stick figure shows clear arm and leg movement through a full Dance Party loop. Motion stays smooth when the loop repeats.
- [x] The head can move and tilt. The face outline, eyes, and mouth move together and retain their shape and proportions.
- [x] The torso and limbs stay connected as the Character moves. A body part can hide another part when it passes in front.
- [x] The fix applies only to newly created Characters. Verify that a Character saved before the change still loads and plays with its existing Rig.
- [x] Record before and after Stage playback of the stick figure under the same conditions. Check the [upright Drawing](../../tests/fixtures/pose/upright.jpg) for regressions in face shape, body continuity, and smooth movement.
- [x] Run the automated Stage load check. Confirm that ten Characters stay visible and move during active playback.
- [ ] Verify on the release target machines with Chrome casting to Chromecast at 1080p. Confirm that the Stage renders at about 60 FPS or higher with ten Characters. Record the results against the [release verification guide](../../docs/release-verification.md).

## Comments

Adjacent depth layers moved their shared edges with different joint weights. During large turns the edges separated. Shoulder weights also pulled on the chin. For new Humanoid Rigs with narrow torsos, shared edges now use the same weights, the face moves with the head, and the neck bends into the shared shoulder stroke. The Stage limits large turns for these Rigs and keeps the depth layers for overlap.

- The [Chromium regression](../../web/tests/stick-figure-dance.spec.ts) uploads the original Drawing with the trained pose model. It checks 133 poses through a full Dance Party loop and the start of the next loop. The check measures body continuity, face area, and arm and leg movement.
- The silent Stage recordings show the [original playback](evidence/stick-figure-dance/before.mp4) and the [fixed playback](evidence/stick-figure-dance/after.mp4). Both start from the same track position and use the same viewport and crop. The previously saved Character also loaded and played. Its Rig file stayed byte-for-byte identical.
- The upright Drawing produced identical Rig and cutout files before and after the change. Its playback still shows the distortion present in the original build.
- The fast checks, real pose model tests, 16 Chromium tests, and mobile WebKit test passed. The Stage load test kept ten Characters visible and moving in all three Show Modes.
