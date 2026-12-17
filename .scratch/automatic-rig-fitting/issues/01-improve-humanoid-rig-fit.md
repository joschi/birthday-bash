# 01: Improve the default Humanoid Rig fit

**What to build:** When a Player selects **Create New Character**, fit the default Humanoid Rig to the Drawing. Mark uncertain joints in the preview so the Player can move a joint or select the Wobble Rig and then send the Character to the Stage.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] In the upload preview, fit an upright figure and a narrow stick figure with zero joint drags. Check that the joints follow the visible anatomy, including the narrow shoulders and hips.
- [ ] For a human-shaped Drawing with confident face and torso keypoints and low limb confidence, keep the selected Humanoid Rig visible and mark the uncertain limb joints. Check that a Player can move a joint and publish the result. Repeat with the Wobble Rig.
- [ ] Load a Character saved before the change and check that it uses its saved Rig. Submit a replacement Drawing through **Update My Character** and check that the existing fitting behavior applies.
- [ ] Add automated checks for the preview fit, uncertainty indicators, and publication. Cover saved Rigs and replacement Drawings through the existing test interfaces.
