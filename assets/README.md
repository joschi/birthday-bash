# Starter assets

Keep this directory next to the server binary, or pass `--assets-dir PATH`.
The server also looks for `assets/` in its working directory. It serves the
`backdrops/`, `motion/`, `music/`, and `props/` directories at the matching
`/assets/` URLs. Follow the [model preparation steps](../scripts/pose/README.md)
to create `drawn_humanoid_pose.onnx` and enable humanoid pose detection.

| Path | Source | Terms |
| --- | --- | --- |
| `motion/wave.bvh` | Original Birthday Bash wave. | CC0. |
| `motion/meta-dab.bvh` | [Meta AnimatedDrawings dab](https://github.com/facebookresearch/AnimatedDrawings/blob/b859684857519c7424da51a0b0862fbd1fd258f4/examples/bvh/fair1/dab.bvh) | MIT. See [AnimatedDrawings license](motion/AnimatedDrawings-LICENSE.txt). |
| `motion/dance.bvh` | CMU dance take 05_02. [Bruce Hahne's BVH conversion](https://github.com/una-dinosauria/cmu-mocap/blob/09a07f54f3bbb58797325f009282d0b2048a2871/data/005/05_02.bvh). | CMU Motion Capture Database terms. |
| `motion/idle.bvh` | CMU idle take 140_06. [Bruce Hahne's BVH conversion](https://github.com/una-dinosauria/cmu-mocap/blob/09a07f54f3bbb58797325f009282d0b2048a2871/data/140/140_06.bvh). | CMU Motion Capture Database terms. |
| `motion/cheer.bvh` | First 480 frames of CMU take 13_29 (jumping jacks). [Bruce Hahne's BVH conversion](https://github.com/una-dinosauria/cmu-mocap/blob/09a07f54f3bbb58797325f009282d0b2048a2871/data/013/13_29.bvh). | CMU Motion Capture Database terms. |
| `music/dance.ogg` | Fupi, [Elevate happy-part loop](https://opengameart.org/content/elevate-instrument-tracks). | CC0. |
| `music/happy-birthday.ogg` | Synthesized instrumental. [Public-domain melody by the Hill sisters](https://www.wipo.int/en/web/wipo-magazine/articles/in-the-courts-court-confirms-legal-status-of-happy-birthday-to-you-55581). | CC0 recording. |
| `music/twinkle.ogg`, `music/twinkle-slow.ogg` | Two rhyme beds based on [the traditional French melody](https://www.loc.gov/item/2023838232/). | CC0 recordings. |
| `backdrops/*.svg`, `props/*.svg` | Original Birthday Bash vectors. | CC0. |

The motion data comes from the [CMU Graphics Lab Motion Capture Database](https://mocap.cs.cmu.edu/),
supported by NSF grant 0196217. CMU permits use in projects, including commercial
projects. The motion data itself cannot be resold. See the [cgspeed release](https://sites.google.com/a/cgspeed.com/cgspeed/motion-capture/the-motionbuilder-friendly-bvh-conversion-release-of-cmus-motion-capture-database)
and [conversion notes](motion/CMU-READMEFIRST.txt). The cgspeed clips
start with a calibration frame in the T-pose.

The original motion, vectors, and recordings in this bundle are dedicated to the public
domain under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
Run `python3 scripts/pose/render-instrumentals.py` with FFmpeg and libopus to
regenerate the three instrumental recordings.
