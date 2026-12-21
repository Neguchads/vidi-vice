# worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
"""Regression checks for the external-catalogue packaging profiles."""
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
PACKAGE = ROOT / "tools" / "package.py"
PROPS = ROOT / "core" / "src" / "props.rs"


def embedded_catalogues():
    text = PROPS.read_text(encoding="utf-8")
    match = re.search(r"files!\(\s*(.*?)\s*\)", text, re.S)
    if not match:
        raise AssertionError("core embedded catalogue list was not found")
    return re.findall(r'"([^"\r\n]+\.(?:txt|tsv))"', match.group(1))


class PackageDataTests(unittest.TestCase):
    def run_validate(self, data_dir, profile):
        return subprocess.run(
            [sys.executable, str(PACKAGE), "--data", str(data_dir), "--profile", profile, "--validate-only"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        )

    def make_data_dir(self):
        ROOT.joinpath("target").mkdir(exist_ok=True)
        return tempfile.TemporaryDirectory(prefix="package-data-test-", dir=ROOT / "target")

    def test_manifest_catalogues_match_core_and_include_animations(self):
        names = embedded_catalogues()
        self.assertEqual(len(names), 12)
        self.assertEqual(len(names), len(set(names)))
        self.assertIn("animations.tsv", names)
        self.assertTrue({"vehicles.txt", "vehicle-names.txt", "ped-models.tsv", "animations.tsv"}.issubset(names))

    def test_installed_runtime_accepts_the_four_available_catalogues_and_lists_omissions(self):
        with self.make_data_dir() as temp:
            data = pathlib.Path(temp)
            for name in ("vehicles.txt", "vehicle-names.txt", "ped-models.tsv", "animations.tsv"):
                (data / name).write_text("fixture\n", encoding="utf-8")
            result = self.run_validate(data, "installed-runtime")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Profile: installed-runtime", result.stdout)
        self.assertIn("Available input catalogues: 4", result.stdout)
        self.assertIn("Unavailable catalogues: 8", result.stdout)
        self.assertIn("Source commit: ", result.stdout)
        self.assertIn("Source worktree dirty: ", result.stdout)
        self.assertIn("LOCAL ONLY", result.stdout)
        self.assertIn("MISSING (empty compile-time slot)  props.txt", result.stdout)

    def test_complete_profile_rejects_missing_catalogues_before_build(self):
        with self.make_data_dir() as temp:
            data = pathlib.Path(temp)
            for name in ("vehicles.txt", "vehicle-names.txt", "ped-models.tsv", "animations.tsv"):
                (data / name).write_text("fixture\n", encoding="utf-8")
            result = self.run_validate(data, "complete")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("complete profile requires all 12 embedded catalogues", result.stderr)
        self.assertIn("props.txt", result.stderr)

    def test_installed_runtime_rejects_missing_required_catalogue(self):
        with self.make_data_dir() as temp:
            data = pathlib.Path(temp)
            for name in ("vehicles.txt", "vehicle-names.txt", "animations.tsv"):
                (data / name).write_text("fixture\n", encoding="utf-8")
            result = self.run_validate(data, "installed-runtime")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("ped-models.tsv", result.stderr)
        self.assertIn("installed-runtime profile is missing required catalogues", result.stderr)

    def test_complete_rejects_empty_catalogue(self):
        with self.make_data_dir() as temp:
            data = pathlib.Path(temp)
            for name in embedded_catalogues():
                (data / name).write_text("fixture\n", encoding="utf-8")
            (data / "animations.tsv").write_bytes(b"")
            result = self.run_validate(data, "complete")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("complete profile requires all 12 embedded catalogues", result.stderr)
        self.assertIn("animations.tsv", result.stderr)

    def test_complete_profile_accepts_all_embedded_catalogues(self):
        with self.make_data_dir() as temp:
            data = pathlib.Path(temp)
            for name in embedded_catalogues():
                (data / name).write_text("fixture\n", encoding="utf-8")
            result = self.run_validate(data, "complete")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Profile: complete", result.stdout)
        self.assertIn("Available input catalogues: 12", result.stdout)
        self.assertIn("Unavailable catalogues: 0", result.stdout)


if __name__ == "__main__":
    unittest.main()
