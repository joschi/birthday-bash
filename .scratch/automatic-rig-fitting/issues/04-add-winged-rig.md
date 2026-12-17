# 04: Add the Winged Rig

**What to build:** A Player can select **Two legs and two wings** in **Create New Character**, fit a front-view animal Drawing, and send a Character with moving wings or flippers to the Stage.

**Blocked by:** 01 (joint uncertainty in the preview) and 02 (animal fitting method).

**Status:** ready-for-agent

- [ ] Create Characters from a front-view bird or bat with spread wings and a front-view penguin with flippers down. With zero joint drags, check in the preview that the joints follow the two visible legs and both wings or flippers.
- [ ] For a Drawing with a hidden limb or touching limbs that make the fit uncertain, keep **Two legs and two wings** selected and mark the affected joints. Check that the Player can move a joint and publish the result. Repeat with the Wobble Rig.
- [ ] In Dance Party, Birthday Bash, and Rhyme Theater, verify that a Winged Character stays visible and stays on the ground. Check that its wings or flippers move relative to its torso. Switch Show Modes while the Character is on Stage.
- [ ] Add automated checks for the preset, preview, publication, and rendered motion. For a Drawing with a wing or flipper touching the body or a leg, check that its layer follows its own joint chain and that the torso and leg layers follow their respective joints.
