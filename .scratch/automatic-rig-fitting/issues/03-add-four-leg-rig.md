# 03: Add the Four-Leg Rig

**What to build:** A Player can select **Four legs** in **Create New Character**, fit a side-view animal Drawing, and send a Character with stepping legs to the Stage.

**Blocked by:** 01 (joint uncertainty in the preview) and 02 (animal fitting method).

**Status:** ready-for-agent

- [ ] Create Characters from a side-view dog or cat and a long-necked giraffe with four visible legs. Include a mirrored view. With zero joint drags, check in the preview that the four leg chains follow the visible legs.
- [ ] For a Drawing with a hidden limb or touching legs that make the fit uncertain, keep **Four legs** selected and mark the affected joints. Check that the Player can move a joint and publish the result. Repeat with the Wobble Rig.
- [ ] In Dance Party, Birthday Bash, and Rhyme Theater, verify that a Four-Leg Character stays visible and its legs step relative to its torso. Switch Show Modes while the Character is on Stage.
- [ ] Add automated checks for the preset, preview, publication, and rendered motion. For a Drawing with touching legs, check that each leg layer follows its own joint chain.
