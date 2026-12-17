# Compare local fitting methods for animal Rigs

Use silhouette scans for the Four-Leg and Winged Rigs. On these reference Drawings, the scans kept all visible, unambiguous joints within 14 pixels of their annotated positions. They also identified the expected uncertain joints. Start with this method and keep fitting local.

## Repeat the comparison

Run `python3 scripts/pose/compare-animal-fit.py` from the repo root. It verifies the [reference Drawings](../../tests/fixtures/animal-rig), then prints each annotated position, estimated position, correction, and uncertainty flag as JSON. Coordinates use pixels in the original 256 × 256 Drawing. Use `--write-fixtures` to regenerate the PNG files.

| Drawing | Bounding-box ratios, mean error in pixels | Silhouette scans, mean error in pixels | Scans flag for review |
| --- | ---: | ---: | --- |
| Side-view dog | 17.2 | 4.6 | None |
| Long-necked giraffe | 10.2 | 6.4 | None |
| Mirrored dog | 26.4 | 4.6 | None |
| Bird with spread wings | 8.1 | 5.2 | None |
| Penguin with flippers down | 12.0 | 6.9 | None |
| Dog with the second leg hidden, counting from the left | 17.7 | 4.8 | All three joints on that leg |
| Penguin with the left flipper touching its leg | 9.1 | 7.1 | Left flipper elbow and tip and left leg knee |

These are original digital Drawings. Their joint labels record the intended bends and attachment points. The mean includes visible joints with a single expected position. The report lists each visible joint more than 14 pixels from its label for correction. The fixed ratios miss joints as body proportions or orientation change and produce no uncertainty flags.

## Fitting method

- **Four-Leg Rig.** Find the most common count of separate ink runs in rows near the bottom of the silhouette. Use their centers for the feet, in left-to-right order. Follow each foot toward the body to fit its knee and attach its leg. If a run is missing, use a proportional estimate for that joint chain and mark the chain for review.
- **Winged Rig.** Use lower ink runs for the feet and the outer columns for the wing or flipper tips. Estimate the attachment from the body area. Use the center of the ink run nearest the line from attachment to tip for the elbow. For a flipper that joins leg ink, mark the affected joints and keep the joints on the clear side available.

The comparison operates on isolated ink. The application must use its Drawing cutout, which can differ near narrow gaps. These fixtures also omit camera shadows, wrinkles, and severe perspective. A trained animal pose model would need labeled Drawings and an evaluation set that covers those conditions. The measured result supports using silhouette scans for the initial supported views and reviewing model options if tests on photographed Drawings show a need.
