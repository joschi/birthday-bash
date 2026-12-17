#!/usr/bin/env python3
"""Build original reference Drawings and compare two local fitting methods."""

import argparse
from collections import Counter
from itertools import combinations
import json
from math import hypot
from pathlib import Path
import struct
import zlib

SIZE = 256
FIXTURES = Path(__file__).resolve().parents[2] / "tests/fixtures/animal-rig"


def drawing(name):
    """Return ink and anatomical labels in Drawing coordinates."""
    ink = set()
    joints = {}
    uncertain = set()

    def ellipse(center, radii):
        x, y = center
        rx, ry = radii
        for row in range(y - ry, y + ry + 1):
            for col in range(x - rx, x + rx + 1):
                if ((col - x) / rx) ** 2 + ((row - y) / ry) ** 2 <= 1:
                    ink.add((col, row))

    def stroke(points, radius):
        for (x1, y1), (x2, y2) in zip(points, points[1:]):
            length = max(abs(x2 - x1), abs(y2 - y1))
            for step in range(length + 1):
                x = round(x1 + (x2 - x1) * step / length)
                y = round(y1 + (y2 - y1) * step / length)
                ellipse((x, y), (radius, radius))

    def limb(prefix, names, points, radius, visible=True):
        joints.update(zip((f"{prefix}_{part}" for part in names), points))
        if visible:
            stroke(points, radius)
        else:
            uncertain.update(f"{prefix}_{part}" for part in names)

    if name.startswith("dog") or name == "giraffe":
        giraffe = name == "giraffe"
        torso = (128, 130) if giraffe else (134, 117)
        head = (55, 39) if giraffe else (50, 93)
        ellipse(torso, (65, 16) if giraffe else (64, 22))
        ellipse(head, (20, 10) if giraffe else (23, 16))
        stroke([head, (81, 132) if giraffe else (84, 119)], 9)
        stroke([(190, torso[1]), (216, torso[1] - 25)], 4)
        stroke([(head[0], head[1] - 5), (head[0] + 8, head[1] - 17)], 4)
        if giraffe:
            stroke([(43, 35), (41, 22)], 3)
            stroke([(57, 34), (57, 22)], 3)
        roots = [75, 111, 155, 185]
        ankles = [65, 115, 145, 197] if giraffe else [62, 114, 153, 202]
        joints.update(torso=torso, head=head)
        for index, (root, foot) in enumerate(zip(roots, ankles), 1):
            knee = ((root + foot) // 2, 181 if giraffe else 159)
            points = [(root, torso[1] + 8), knee, (foot, 225 if giraffe else 196)]
            limb(f"leg_{index}", ("root", "knee", "foot"), points, 6 if giraffe else 8,
                 visible=name != "dog-hidden" or index != 2)
        if name == "dog-mirrored":
            ink = {(SIZE - 1 - x, y) for x, y in ink}
            joints = {
                f"leg_{5 - int(key[4])}{key[5:]}" if key.startswith("leg_") else key:
                (SIZE - 1 - x, y)
                for key, (x, y) in joints.items()
            }
        return "four_leg", ink, joints, uncertain

    penguin = name.startswith("penguin")
    torso = (128, 133)
    head = (128, 60)
    ellipse(torso, (40, 60) if penguin else (27, 46))
    ellipse(head, (26, 29) if penguin else (21, 25))
    stroke([(128, 61), torso], 16)
    ellipse((128, 79), (10, 5))
    joints.update(torso=torso, head=head)
    for side, sign in [("left", -1), ("right", 1)]:
        def point(dx, y):
            return 128 + sign * dx, y

        wing = [point(24, 103), point(48, 132), point(68, 166)] if penguin else [
            point(18, 99), point(54, 91), point(96, 116)
        ]
        leg = [point(13, 167), point(15, 194), point(20, 218)]
        limb(f"{side}_wing", ("root", "elbow", "tip"), wing, 8)
        limb(f"{side}_leg", ("root", "knee", "foot"), leg, 7)
        ellipse(leg[-1], (12, 5))
    if name == "penguin-touching":
        stroke([(60, 166), (82, 166), (113, 194)], 6)
        uncertain.update(("left_wing_elbow", "left_wing_tip", "left_leg_knee"))
    return "winged", ink, joints, uncertain


def groups(values):
    runs = []
    for value in sorted(values):
        if runs and value == runs[-1][1] + 1:
            runs[-1] = runs[-1][0], value
        else:
            runs.append((value, value))
    return runs


def center(run):
    return sum(run) / 2


def column(ink, x):
    return [y for y in range(SIZE) if (x, y) in ink]


def silhouette(ink, kind, expected):
    rows = {y: groups(x for x in range(SIZE) if (x, y) in ink) for y in range(SIZE)}
    top = min(y for _, y in ink)
    bottom = max(y for _, y in ink)
    left = min(x for x, _ in ink)
    right = max(x for x, _ in ink)
    height = bottom - top
    width = right - left
    leg_count = 4 if kind == "four_leg" else 2
    # Ignore tiny ink details and compare the most frequent separation near the feet.
    foot_rows = range(bottom - round(0.20 * height), bottom - round(0.035 * height))
    count = Counter(len(rows[y]) for y in foot_rows if rows[y])
    body_rows = [y for y in range(top + round(height * .30),
                                  bottom - round(height * .28)) if rows[y]]
    if not count or not body_rows:
        return expected, set(expected)
    reliable_count = max(count, key=lambda n: (count[n], n))
    candidates = [y for y in foot_rows if len(rows[y]) == reliable_count]
    foot_y = candidates[len(candidates) * 3 // 4]
    body_y = max(body_rows, key=lambda y: max(end - start for start, end in rows[y]))
    body_run = max(rows[body_y], key=lambda run: run[1] - run[0])
    torso_x = center(body_run)
    if kind == "winged":
        torso_x = (left + right) / 2
        body_y = top + round(height * .55)
    head_y = min((y for y in rows if rows[y]), key=lambda y: abs(y - top - height * .11))
    head_x = center(max(rows[head_y], key=lambda run: run[1] - run[0]))
    result = {"head": (head_x, head_y), "torso": (torso_x, body_y)}
    uncertain = set()

    # Find feet in left-to-right order. If a foot is missing, keep the remaining
    # positions and mark the unmatched slot. Ratios only locate that slot.
    labels = [f"leg_{i}" for i in range(1, 5)] if leg_count == 4 else ["left_leg", "right_leg"]
    runs = rows[foot_y]
    if reliable_count > leg_count:
        runs = sorted(sorted(runs, key=lambda run: run[1] - run[0], reverse=True)[:leg_count])
        uncertain.update(f"{label}_{part}" for label in labels
                         for part in ("root", "knee", "foot"))
    if len(runs) == leg_count:
        assignments = dict(zip(labels, runs))
    else:
        indices = min(combinations(range(leg_count), len(runs)), key=lambda slots: sum(
            abs(center(run) - expected[f"{labels[index]}_foot"][0])
            for index, run in zip(slots, runs)
        ))
        assignments = {labels[index]: run for index, run in zip(indices, runs)}
    for label in labels:
        if label not in assignments:
            uncertain.update(f"{label}_{part}" for part in ("root", "knee", "foot"))
            result.update({f"{label}_{part}": expected[f"{label}_{part}"]
                           for part in ("root", "knee", "foot")})
            continue
        x = center(assignments[label])
        root_y = body_y + round(height * (.07 if leg_count == 4 else .18))
        knee_y = (root_y + foot_y) // 2
        result[f"{label}_foot"] = (x, foot_y)
        for part, y in [("root", root_y), ("knee", knee_y)]:
            if not rows.get(y):
                result[f"{label}_{part}"] = expected[f"{label}_{part}"]
                uncertain.add(f"{label}_{part}")
                continue
            run = min(rows[y], key=lambda run: max(run[0] - x, x - run[1], 0))
            inset = min(3, (run[1] - run[0]) // 2)
            fitted_x = min(max(x, run[0] + inset), run[1] - inset)
            result[f"{label}_{part}"] = (fitted_x, y)

    if kind == "winged":
        # The outer column estimates the tip. At the elbow, use the center
        # of the ink run nearest the line from root to tip.
        for side, sign in [("left", -1), ("right", 1)]:
            tip_x = (left if sign < 0 else right) - sign * round(.035 * width)
            root_x = round(torso_x + sign * width * .12)
            elbow_x = round(root_x + (tip_x - root_x) * .43)
            tip_column = column(ink, tip_x)
            root_column = column(ink, root_x)
            elbow_column = column(ink, elbow_x)
            if not (tip_column and root_column and elbow_column):
                for part in ("root", "elbow", "tip"):
                    key = f"{side}_wing_{part}"
                    result[key] = expected[key]
                    uncertain.add(key)
                continue
            tip_y = center((min(tip_column), max(tip_column)))
            root_y = top + round(height * .34)
            root_y = min(root_column, key=lambda y: abs(y - root_y))
            y_guess = root_y + (tip_y - root_y) * .43
            elbow_y = min((center(run) for run in groups(elbow_column)),
                          key=lambda y: abs(y - y_guess))
            result[f"{side}_wing_root"] = (root_x, root_y)
            result[f"{side}_wing_elbow"] = (elbow_x, elbow_y)
            result[f"{side}_wing_tip"] = (tip_x, tip_y)
            # Below a tip, contact ink can join the wing to the leg or body.
            contact_y = round(tip_y + .04 * height)
            sample_x = round((tip_x + elbow_x) / 2)
            if (sample_x, contact_y) in ink and tip_y > body_y:
                uncertain.update((f"{side}_wing_elbow", f"{side}_wing_tip",
                                  f"{side}_leg_knee"))
    return result, uncertain


def proportional(ink, kind):
    left, right = min(x for x, _ in ink), max(x for x, _ in ink)
    top, bottom = min(y for _, y in ink), max(y for _, y in ink)
    if kind == "four_leg":
        ratios = {"torso": (.55, .50), "head": (.16, .40)}
        for index, x in enumerate((.20, .40, .61, .81), 1):
            for part, y in [("root", .56), ("knee", .75), ("foot", .95)]:
                ratios[f"leg_{index}_{part}"] = (x, y)
    else:
        ratios = {"torso": (.50, .55), "head": (.50, .14)}
        for side, sign in [("left", -1), ("right", 1)]:
            for part, x, y in [
                ("wing_root", .13, .36), ("wing_elbow", .28, .36), ("wing_tip", .46, .52),
                ("leg_root", .07, .72), ("leg_knee", .09, .83), ("leg_foot", .11, .96),
            ]:
                ratios[f"{side}_{part}"] = (.50 + sign * x, y)
    return {key: (left + x * (right - left), top + y * (bottom - top))
            for key, (x, y) in ratios.items()}


def png(ink):
    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

    raster = b"".join(
        b"\0" + bytes(33 if (x, y) in ink else 250 for x in range(SIZE))
        for y in range(SIZE)
    )
    header = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 0, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) +
            chunk(b"IDAT", zlib.compress(raster, 9)) + chunk(b"IEND", b""))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write-fixtures", action="store_true")
    args = parser.parse_args()
    names = ("dog", "giraffe", "dog-mirrored", "bird", "penguin", "dog-hidden", "penguin-touching")
    comparisons = {}
    for name in names:
        kind, ink, reference, expected_uncertainty = drawing(name)
        baseline = proportional(ink, kind)
        estimate, detected_uncertainty = silhouette(ink, kind, baseline)
        methods = {}
        for method, points, flags in [("proportional", baseline, set()),
                                      ("silhouette", estimate, detected_uncertainty)]:
            errors = {key: round(hypot(points[key][0] - x, points[key][1] - y), 1)
                      for key, (x, y) in reference.items() if key not in expected_uncertainty}
            methods[method] = {"positions": {key: [round(x, 1), round(y, 1)]
                                             for key, (x, y) in points.items()},
                               "correct": [key for key, error in errors.items() if error > 14],
                               "uncertain": sorted(flags), "mean_error_px": round(sum(errors.values()) / len(errors), 1)}
        comparisons[name] = {"rig": kind, "reference": reference,
                             "review_for_uncertainty": sorted(expected_uncertainty), "methods": methods}
        fixture = FIXTURES / f"{name}.png"
        encoded = png(ink)
        if args.write_fixtures:
            fixture.write_bytes(encoded)
        elif fixture.read_bytes() != encoded:
            raise SystemExit(f"Reference fixture differs from its source: {fixture.name}")
    print(json.dumps(comparisons, indent=2))


if __name__ == "__main__":
    main()
