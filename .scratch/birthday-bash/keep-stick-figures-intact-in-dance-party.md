# Keep stick figures intact in Dance Party

Type: bug
Status: ready-for-agent

## Steps to reproduce

1. Upload the [stick figure Drawing](evidence/stick-figure-dance/drawing.jpg) from the Join page with the default settings.
2. Send the new Character to the Stage.
3. Start Dance Party from the Host console. Watch one full dance loop and the start of the next loop.

## Actual result

The [Stage screenshot](evidence/stick-figure-dance/stage-distortion.png) shows a break at the chin and gaps along the body. The reporter also observed stiff motion.

An offline upload with the real pose model produced a Humanoid Rig. The model placed the shoulder and hip joints to either side of the single torso line. The cause of the visible distortion is still open.

## Acceptance criteria

- [ ] With the default upload settings, the stick figure shows clear arm and leg movement through a full Dance Party loop. Motion stays smooth when the loop repeats.
- [ ] The head can move and tilt. The face outline, eyes, and mouth move together and retain their shape and proportions.
- [ ] The torso and limbs stay connected as the Character moves. A body part can hide another part when it passes in front.
- [ ] The fix applies only to newly created Characters. Verify that a Character saved before the change still loads and plays with its existing Rig.
- [ ] Record before and after Stage playback of the stick figure under the same conditions. Check the [upright Drawing](../../tests/fixtures/pose/upright.jpg) for regressions in face shape, body continuity, and smooth movement.
- [ ] Run the automated Stage load check. Confirm that ten Characters stay visible and move during active playback.
- [ ] Verify on the release target machines with Chrome casting to Chromecast at 1080p. Confirm that the Stage renders at about 60 FPS or higher with ten Characters. Record the results against the [release verification guide](../../docs/release-verification.md).
