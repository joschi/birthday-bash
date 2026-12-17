# Improve automatic Rig fitting and add animal presets

Status: resolved

## Problem Statement

The joints in a Humanoid Rig sometimes miss the body or limbs in the Drawing. A Player must then move joints by hand before sending the Character to the Stage. The available Rig types give animal Drawings limited movement. A four-legged animal needs to step, and an animal with wings or flippers needs to move them.

## Solution

Improve the default Humanoid Rig fit for new Characters. Add **Four legs** and **Two legs and two wings** to the Rig selector in the upload preview. The Player selects an animal preset, and the app fits the joints to the Drawing. The preview marks joints that it cannot place reliably. The Player can adjust those joints or select the Wobble Rig.

The Four-Leg Rig steps with its legs. The Winged Rig moves its wings or flippers while the Character stays on the ground. Both Rigs work in Dance Party, Birthday Bash, and Rhyme Theater.

## User Stories

1. As a Player, I want the default Humanoid Rig to follow the figure in my Drawing, so that I can send it to the Stage with fewer joint edits.
2. As a Player, I want to select **Four legs** for a side-view Drawing, so that its legs can step even when its proportions differ from other animals.
3. As a Player, I want to select **Two legs and two wings** for a front-view Drawing, so that its wings or flippers can move on Stage.
4. As a Player, I want each preset to fit the joints automatically, so that I can send a clear Drawing to the Stage without dragging joints.
5. As a Player, I want the preview to show which joints need attention, so that I can correct the fit before I send the Character to the Stage.
6. As a Player, I want to select the Wobble Rig when the articulated fit is uncertain, so that the Drawing can still perform.
7. As a Player, I want **Update My Character** to retain its current fitting behavior, so that replacing a Drawing remains predictable.
8. As a Host, I want both animal Rigs to move in all three Show Modes, so that I can change the Show Mode while the Characters are on Stage.

## Implementation Decisions

- Apply the new fitting and presets through **Create New Character**. Preserve the current fitting behavior when a Player submits a replacement Drawing through **Update My Character**. Keep previously saved Rigs in place.
- Fit Four-Leg Rigs to side views facing either direction with four visible legs. Fit Winged Rigs to front views with both legs and both wings or flippers visible.
- Keep the selected preset visible when the fit is uncertain. Mark the joints that need attention and keep joint dragging and the Wobble Rig available.
- Compare candidate fitting methods before choosing whether to add an animal pose model. Use the same Drawings for each method. Record joint placement, the joints that need correction, and the cases where the preview should flag uncertainty. Keep fit processing local.

## Testing Decisions

Use the upload preview and Stage as the main checks. Follow the existing joint-edit and Show Mode tests. Check movement of the legs, wings, or flippers independently of whole-body bounce.

| Reference Drawing | Expected fit and motion |
| --- | --- |
| Upright figure and narrow stick figure | The default Humanoid Rig follows the visible anatomy, including the narrow shoulders and hips of the stick figure. |
| Side-view dog or cat and long-necked giraffe, including a mirrored view | The Four-Leg Rig fits the four visible legs and moves them in a step. |
| Front-view bird or bat with spread wings | The Winged Rig fits both legs and both wings. The wings move while the Character stays on the ground. |
| Front-view penguin with flippers down | The Winged Rig fits both legs and both flippers. The flippers move while the Character stays on the ground. |

- [x] Create each reference Character with zero joint drags. Check its fit in the preview and its motion on the Stage.
- [x] Compare candidate methods on a Drawing with a hidden limb and on a Drawing with touching limbs. Include a human-shaped Drawing with confident face and torso keypoints and low confidence in its limbs. Check that the preview flags uncertain joints for the selected preset. Check that the Player can drag a joint or choose the Wobble Rig and publish the result.
- [x] Verify both animal Rigs in Dance Party, Birthday Bash, and Rhyme Theater. Check that the Characters stay visible and move their intended limbs.
- [x] Load a Character saved before the change. Verify that it uses its saved Rig. Submit a replacement Drawing with **Update My Character** and verify that the existing fitting behavior applies.

## Out of Scope

- Automatic animal preset selection and species identification.
- Reliable automatic fitting for poses with hidden limbs or views outside the agreed coverage.
- Retroactive fitting of saved Characters and changes to the replacement Drawing workflow.
- Flight and species-specific choreography.

## Further Notes

The [stick figure Drawing](../birthday-bash/evidence/stick-figure-dance/drawing.jpg) is also used in a separate issue about distortion during Dance Party. This spec checks joint placement during fitting. The other issue checks the rendered shape through playback. [Dance Party distortion issue](../birthday-bash/keep-stick-figures-intact-in-dance-party.md)

## Comments

- The [Humanoid Rig ticket](issues/01-improve-humanoid-rig-fit.md) records the real ONNX and browser checks, including saved Rigs and replacement Drawings.
- The [animal fitting comparison](animal-fit-comparison.md) supports local silhouette fitting. The [Four-Leg Rig ticket](issues/03-add-four-leg-rig.md) and [Winged Rig ticket](issues/04-add-winged-rig.md) record joint placement and Stage motion on generated digital reference Drawings.
- `make check-fast` and seven targeted Chromium cases passed at `6e942d2`.
