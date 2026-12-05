# Three.js GPU Linear Blend Skinning Behind a Pluggable Deformer Interface

`AnimatedDrawings` uses per-frame CPU As-Rigid-As-Possible (ARAP) mesh deformation, which can bottleneck laptop CPUs when animating 10 **Characters** at 60 FPS while Chrome encodes a Chromecast tab stream. We use `Three.js` (`OrthographicCamera`, `SkinnedMesh`, `BVHLoader`) with GPU Linear Blend Skinning (LBS) as the default renderer, isolated behind a `CharacterDeformer` interface so a Rust/WASM ARAP solver can be swapped in later without changing **Rig** formats or **Stage** choreography.

## Considered Options

- **CPU/WASM ARAP from day one:** Deferred behind `CharacterDeformer` to avoid risking frame drops during Chromecast tab capture on integrated graphics.
- **PixiJS 2D renderer:** Rejected because PixiJS lacks native `.bvh` loading and `SkinnedMesh` bone skinning, requiring custom skeletal shaders.
