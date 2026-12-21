# Pose test fixtures

- `upright.jpg` is Drawing 2841 from the MIT-licensed
  [Amateur Drawings Dataset](https://github.com/facebookresearch/AnimatedDrawings#amateur-drawings-dataset).
  This is a JPEG conversion of the archive PNG. See the
  [MIT license](../../../assets/motion/AnimatedDrawings-LICENSE.txt).
  Its COCO box is `[43.81, 45.71, 298.03, 426.92]` in `[x, y, width, height]`
  format at 384 × 512 pixels. The training workflow excludes this Drawing.
- `non-humanoid.png` is an original cake Drawing for the rejection test.
- `contract.onnx` is a synthetic graph with a float32 input of shape
  `[1, 3, 64, 64]` and one constant output of shape `[1, 56, 1]`.
  It returns the box `[32, 32, 32, 32]` in center/size format, a score of
  0.9, and 17 copies of the keypoint `[32, 32, 0.75]`.
  The release check uses it with the cake Drawing. Its confident keypoints
  fall inside the cutout, so the server returns a Humanoid Rig.
- `contract-confidence.onnx` uses the same graph with a model cutoff of `0.95`.
  The detector rejects its `0.9` score.
