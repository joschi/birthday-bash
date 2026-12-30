# Birthday Bash

A local-first party application where players photograph hand-drawn characters on paper and watch them perform together in curated scenes on a shared TV screen.

## Language

**Drawing**:
A raw photograph of a hand-drawn figure on paper, uploaded by a player.
_Avoid_: Sketch, scan, photo, image

**Rig**:
The extracted RGBA cutout texture, 2D triangular mesh, and articulated skeleton derived from a **Drawing**.
_Avoid_: Model, puppet, sprite

**Rig fitting**:
The selection of a **Rig** type and the placement of its joints to match a **Drawing**.

**Rig motion**:
Changes to a **Character**’s pose, shape, or lift while it waits, performs, or travels on **Stage**.

**Humanoid Rig**:
A 17-joint skeletal **Rig** mapped to human-like anatomy (head, torso, arms, legs) for full motion retargeting.
_Avoid_: Human skeleton, full rig

**Four-Leg Rig**:
A **Rig** for an animal **Drawing** with four articulated legs.

**Winged Rig**:
A **Rig** for an animal **Drawing** with two articulated legs and two articulated wings or flippers.

**Wobble Rig**:
A 3-bone squash-and-stretch **Rig** for **Drawings** that have no suitable articulated fit.
_Avoid_: Blob rig, simple rig, fallback skeleton

**Character**:
A named, persisted entity combining a **Drawing** and its **Rig**, ready to perform on **Stage** or wait **Backstage**.
_Avoid_: Player avatar, actor, performer

**Stage**:
The live performance area for up to 10 **Characters**, displayed full-screen and cast to the TV.
_Avoid_: Scene, canvas, screen, TV view

**Stage roster**:
The ordered list of **Characters** assigned to the **Stage**.

**Stage travel**:
The visible movement of a **Character** onto, off, or between positions on **Stage**.

**Spotlight**:
A visual emphasis on one **Character** on **Stage**.

**Spotlight selection**:
The choice of which **Character** receives the **Spotlight**. The **Host** selection takes priority over the automatic choice of the current **Show Mode**.

**Backstage**:
The roster of saved **Characters** that are off **Stage**.
_Avoid_: Gallery, bench, queue, reserve

**Show Mode**:
A curated preset experience (*Birthday Bash*, *Dance Party*, *Rhyme Theater*) that coordinates choreography, backdrop, props, and audio on **Stage**.
_Avoid_: Scene mode, game mode, template

**Player**:
A party guest using a mobile device to upload **Drawings** and send **Characters** to the **Stage**.
_Avoid_: User, client, participant

**Host**:
The party operator who controls **Show Modes**, **Birthday** personalization, and which **Characters** are on **Stage** or **Backstage**.
_Avoid_: Admin, director, moderator
