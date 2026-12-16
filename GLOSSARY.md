# Birthday Bash

A local-first party application where players photograph hand-drawn characters on paper and watch them perform together in curated scenes on a shared TV screen.

## Language

**Drawing**:
A raw photograph of a hand-drawn figure on paper, uploaded by a player.
_Avoid_: Sketch, scan, photo, image

**Rig**:
The extracted RGBA cutout texture, 2D triangular mesh, and articulated skeleton derived from a **Drawing**.
_Avoid_: Model, puppet, sprite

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
The live 10-slot performance area displayed full-screen and cast to the TV.
_Avoid_: Scene, canvas, screen, TV view

**Backstage**:
Persisted **Characters** not currently assigned to one of the 10 active **Stage** slots.
_Avoid_: Gallery, bench, queue, reserve

**Show Mode**:
A curated preset experience (*Birthday Bash*, *Dance Party*, *Rhyme Theater*) that coordinates choreography, backdrop, props, and audio on **Stage**.
_Avoid_: Scene mode, game mode, template

**Player**:
A party guest using a mobile device to upload **Drawings** and send **Characters** to the **Stage**.
_Avoid_: User, client, participant

**Host**:
The party operator controlling **Show Modes**, **Stage** slots, **Birthday** personalization, and the **Backstage** roster.
_Avoid_: Admin, director, moderator
