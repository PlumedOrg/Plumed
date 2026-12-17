"""Tauri plugin versions: python -m unittest discover -s scripts -p 'test_*.py'

`tauri build` refuses an npm plugin (`@tauri-apps/plugin-x`) whose major.minor differs from its
crate (`tauri-plugin-x`) in Cargo.lock, but only minutes into the release workflow. This test,
run by the pre-push hook, catches it first (an upstream merge once kept our Cargo.lock while
package.json took upstream's npm bumps).
"""

import json
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NPM_SCOPE = "@tauri-apps/"


def locked_crate_versions(cargo_lock: str) -> dict[str, list[str]]:
    """Every version of every package in Cargo.lock: {"tauri-plugin-log": ["2.10.2"]}."""
    versions: dict[str, list[str]] = {}
    for name, version in re.findall(r'^name = "([^"]+)"\nversion = "([^"]+)"', cargo_lock, re.MULTILINE):
        versions.setdefault(name, []).append(version)
    return versions


def npm_minimum(spec: str) -> str:
    """Lowest version a simple range allows: "~2.14.1" and "^2.14.1" give "2.14.1"."""
    return spec.lstrip("^~=")


def major_minor(version: str) -> tuple[str, str]:
    major, minor = version.split(".")[:2]
    return major, minor


def mismatches(package_json: dict, crates: dict[str, list[str]]) -> list[str]:
    """npm packages whose crate is locked to another major.minor, as readable lines."""
    found = []
    for package, spec in package_json.get("dependencies", {}).items():
        if not package.startswith(NPM_SCOPE):
            continue
        name = package.removeprefix(NPM_SCOPE)
        crate = "tauri" if name == "api" else f"tauri-{name}"
        wanted = major_minor(npm_minimum(spec))
        locked = crates.get(crate, [])
        if len(locked) > 0 and all(major_minor(version) != wanted for version in locked):
            found.append(f"{crate} {', '.join(locked)} vs {package} {spec}")
    return found


class TauriVersionsTest(unittest.TestCase):
    def test_every_npm_plugin_matches_its_locked_crate(self):
        package_json = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))
        crates = locked_crate_versions((ROOT / "src-tauri" / "Cargo.lock").read_text(encoding="utf-8"))
        self.assertIn("tauri-plugin-log", crates, "Cargo.lock parsing found no Tauri plugin")
        self.assertEqual(
            mismatches(package_json, crates),
            [],
            "update the crates with `cargo update -p <crate> --precise <npm version>` in src-tauri",
        )

    def test_a_lagging_crate_is_reported(self):
        lock = 'name = "tauri-plugin-log"\nversion = "2.7.1"\n\nname = "tauri-plugin-store"\nversion = "2.5.1"\n'
        package_json = {
            "dependencies": {
                "@tauri-apps/plugin-log": "~2.10.2",
                "@tauri-apps/plugin-store": "~2.5.0",
                "@tauri-apps/plugin-fs": "^2.4.0",
                "react": "^19.0.0",
            }
        }
        self.assertEqual(
            mismatches(package_json, locked_crate_versions(lock)),
            ["tauri-plugin-log 2.7.1 vs @tauri-apps/plugin-log ~2.10.2"],
        )


if __name__ == "__main__":
    unittest.main()
