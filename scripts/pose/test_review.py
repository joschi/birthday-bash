"""Test pose evaluation gates without a trained model."""

from hashlib import sha256
import json
from pathlib import Path
import tempfile
import unittest

from compare_previews import load_manifest, load_sets, score, score_corrections
from run import Run


class ReviewTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)

    def manifest(self, name, data):
        directory = self.root / name
        directory.mkdir()
        entries = []
        for index, (content, kind, source) in enumerate(data):
            image = directory / f"{index}.png"
            image.write_bytes(content)
            entries.append({"case": f"case-{index}", "file": image.name, "expected": kind,
                            "sha256": sha256(content).hexdigest(), "source": source})
        path = directory / "manifest.json"
        path.write_text(json.dumps(entries), encoding="utf-8")
        return path

    def test_rejects_duplicate_drawings_before_a_run(self):
        manifest = self.manifest("duplicate", [(b"same", "humanoid", ""), (b"same", "non-humanoid", "")])
        with self.assertRaisesRegex(ValueError, "repeated Drawing"):
            load_manifest(manifest)

    def test_rejects_calibration_drawing_reencoded_for_release(self):
        source = "amateur_drawings/a/one.png"
        calibration = self.manifest("calibration", [(b"one", "humanoid", source),
                                                    (b"two", "non-humanoid", "")])
        release = self.manifest("release", [(b"three", "humanoid", source),
                                            (b"four", "non-humanoid", "")])
        with self.assertRaisesRegex(ValueError, "same Drawing"):
            load_sets(calibration, release)

    def test_reports_false_rigs_and_checks_blind_counts(self):
        rows = [{"case": "figure", "expected": "humanoid"},
                {"case": "paper", "expected": "non-humanoid"}]
        baseline = {"figure": {"rig_type": "humanoid"}, "paper": {"rig_type": "rejected"}}
        candidate = {"figure": {"rig_type": "humanoid"}, "paper": {"rig_type": "humanoid"}}
        result = score(rows, baseline, candidate)
        self.assertFalse(result["rig_selection_passed"])
        self.assertEqual(result["models"]["candidate"]["false_humanoid"], ["paper"])
        self.assertEqual(result["models"]["candidate"]["missed_humanoid"], [])
        key = {"001": ["candidate", "figure"], "002": ["baseline", "figure"]}
        counts = self.root / "counts.csv"
        counts.write_text("preview,corrections\n001,1\n", encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "every paired"):
            score_corrections(result, counts, key)
        counts.write_text("preview,corrections\n001,1\n002,2\n", encoding="utf-8")
        self.assertTrue(score_corrections(result, counts, key)["joint_corrections_passed"])

    def test_records_failed_stage_and_recovers_on_a_new_attempt(self):
        run = Run(self.root / "status.json", {"hardware": {"macos-arm64": "Mac", "linux-x86_64": "Lab"}})

        def fail(attempt, progress):
            self.assertEqual(attempt, 1)
            progress("Saved a Drawing")
            raise RuntimeError("Download stopped")

        with self.assertRaisesRegex(RuntimeError, "Download stopped"):
            run.step("download", fail)
        self.assertEqual(run.status["steps"]["download"]["progress"], "Saved a Drawing")
        self.assertEqual(run.status["steps"]["download"]["state"], "failed")
        self.assertEqual(run.step("download", lambda attempt, _: attempt), 2)
        self.assertEqual(run.status["hardware"]["linux-x86_64"]["state"], "pending")
        self.assertEqual(run.status["hardware"]["linux-x86_64"]["owner_or_location"], "Lab")

    def test_release_waits_for_both_hardware_results(self):
        run = Run(self.root / "status.json", {"hardware": {"macos-arm64": "Mac", "linux-x86_64": "Lab"}})
        run.status["steps"]["release"] = {"result": {"rig_selection_passed": True}}
        run.release_status()
        self.assertEqual(run.status["release_state"], "pending joint review")
        run.status["joint_review"] = {"joint_corrections_passed": True}
        run.status["hardware"]["macos-arm64"]["state"] = "passed"
        run.release_status()
        self.assertEqual(run.status["release_state"], "pending hardware checks")
        run.status["hardware"]["linux-x86_64"]["state"] = "passed"
        run.release_status()
        self.assertEqual(run.status["release_state"], "passed")


if __name__ == "__main__":
    unittest.main()
