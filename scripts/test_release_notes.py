"""Tests of release_notes.py: python -m unittest discover -s scripts -p 'test_*.py'"""

import json
import random
import re
import tempfile
import unittest
from pathlib import Path

from release_notes import ROOT_CHANGELOG, changelog_versions, cumulative_notes, read_changelog, version_key

SCRIPTS = Path(__file__).resolve().parent


def write_changelogs(folder: Path, versions: list[str]) -> None:
    for version in versions:
        (folder / version).mkdir()
        (folder / version / "CHANGELOG.md").write_text(
            f"# Plumed {version} (2026-12-10)\n\nChangements :\n\n- change of {version}\n", encoding="utf-8"
        )


def titles(notes: str) -> list[str]:
    return re.findall(r"^# Plumed (\S+)", notes, re.MULTILINE)


class VersionKeyTest(unittest.TestCase):
    def test_shared_fixture_order(self):
        """Same order as compareVersions (src/features/changelog/compare-versions.test.ts)."""
        ascending = json.loads((SCRIPTS / "fixtures" / "version-order.json").read_text())["ascending"]
        shuffled = ascending[:]
        random.Random(0).shuffle(shuffled)
        self.assertEqual(sorted(shuffled, key=version_key), ascending)

    def test_refuses_garbage(self):
        for bad in ["", "v1.0.0", "1.0.0-", "latest"]:
            with self.assertRaises(ValueError, msg=bad):
                version_key(bad)


class CumulativeNotesTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.dir = Path(self.temp.name)

    def tearDown(self):
        self.temp.cleanup()

    def test_joins_whole_changelogs_newest_first(self):
        write_changelogs(self.dir, ["1.10.1", "1.11.0", "1.11.1"])
        notes = cumulative_notes(self.dir, "1.11.1")
        self.assertEqual(titles(notes), ["1.11.1", "1.11.0", "1.10.1"])
        self.assertEqual(notes.split("\n\n# ")[1], read_changelog(self.dir, "1.11.0").removeprefix("# "))
        self.assertIn("- change of 1.10.1", notes)
        self.assertFalse(notes.endswith("\n"))

    def test_leaves_out_newer_versions(self):
        write_changelogs(self.dir, ["1.10.1", "1.11.0", "1.11.1", "1.12.0-beta.1"])
        self.assertEqual(titles(cumulative_notes(self.dir, "1.11.0")), ["1.11.0", "1.10.1"])

    def test_release_leaves_out_its_betas_and_older_ones(self):
        write_changelogs(self.dir, ["1.4.0-beta.1", "1.4.0", "1.5.0-beta.1", "1.5.0-beta.2", "1.5.0"])
        self.assertEqual(titles(cumulative_notes(self.dir, "1.5.0")), ["1.5.0", "1.4.0"])

    def test_beta_keeps_the_betas_of_its_cycle(self):
        write_changelogs(self.dir, ["1.4.0-beta.1", "1.4.0", "1.5.0-beta.1", "1.5.0-beta.2", "1.5.0-beta.3"])
        self.assertEqual(
            titles(cumulative_notes(self.dir, "1.5.0-beta.2")), ["1.5.0-beta.2", "1.5.0-beta.1", "1.4.0"]
        )

    def test_stops_after_the_last_stable_releases(self):
        versions = [f"1.{minor}.0" for minor in range(15)] + ["1.3.0-beta.1", "1.15.0-beta.1"]
        write_changelogs(self.dir, versions)
        self.assertEqual(
            titles(cumulative_notes(self.dir, "1.14.0", stable_releases=3)), ["1.14.0", "1.13.0", "1.12.0"]
        )
        self.assertEqual(
            titles(cumulative_notes(self.dir, "1.15.0-beta.1", stable_releases=2)),
            ["1.15.0-beta.1", "1.14.0", "1.13.0"],
        )
        self.assertEqual(len(titles(cumulative_notes(self.dir, "1.14.0"))), 10)

    def test_ignores_folders_without_changelog(self):
        write_changelogs(self.dir, ["1.0.0", "1.1.0"])
        (self.dir / "1.0.5").mkdir()
        self.assertEqual(changelog_versions(self.dir), ["1.1.0", "1.0.0"])

    def test_refuses_a_missing_changelog(self):
        write_changelogs(self.dir, ["1.0.0"])
        with self.assertRaisesRegex(ValueError, "missing"):
            cumulative_notes(self.dir, "1.1.0")

    def test_refuses_a_wrong_title(self):
        write_changelogs(self.dir, ["1.0.0"])
        (self.dir / "1.1.0").mkdir()
        (self.dir / "1.1.0" / "CHANGELOG.md").write_text("# Plumed 1.0.9 (2026-12-10)\n- a\n")
        with self.assertRaisesRegex(ValueError, "must start with"):
            cumulative_notes(self.dir, "1.1.0")

    def test_refuses_an_extra_title_in_an_older_changelog(self):
        write_changelogs(self.dir, ["1.1.0"])
        (self.dir / "1.0.0").mkdir()
        (self.dir / "1.0.0" / "CHANGELOG.md").write_text("# Plumed 1.0.0 (2026-12-10)\n# Oops\n")
        with self.assertRaisesRegex(ValueError, "other level one titles"):
            cumulative_notes(self.dir, "1.1.0")


class RealChangelogsTest(unittest.TestCase):
    def test_every_changelog_is_valid(self):
        versions = changelog_versions(ROOT_CHANGELOG)
        self.assertGreater(len(versions), 30)
        for version in versions:
            read_changelog(ROOT_CHANGELOG, version)

    def test_real_notes_stay_short(self):
        """Old apps show the notes raw: keep them readable (about 15 kB at 1.11.1)."""
        newest = changelog_versions(ROOT_CHANGELOG)[0]
        notes = cumulative_notes(ROOT_CHANGELOG, newest)
        self.assertEqual(titles(notes)[0], newest)
        self.assertLess(len(notes.encode()), 40_000)

    def test_real_update_from_1_10_1(self):
        notes = cumulative_notes(ROOT_CHANGELOG, "1.11.1")
        self.assertEqual(titles(notes)[:4], ["1.11.1", "1.11.0", "1.10.1", "1.10.0"])
        self.assertNotIn("1.10.0-beta.1", titles(notes))


if __name__ == "__main__":
    unittest.main()
