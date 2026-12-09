"""Plumed fork (written with Claude Code): the release notes put in latest.json.

The update dialog shows the notes of every version between the running one and
the offered one (`notesToOffer` in src/features/changelog/changelog.helpers.ts),
so latest.json carries several changelogs, not only the newest: whole
changelog/<version>/CHANGELOG.md files, newest first, each starting with its
"# Plumed <version> (date)" title, joined by a blank line.

Kept: every version up to the released one, except the betas of a release that
is listed (its notes sum them up, the dialog drops them the same way), up to
STABLE_RELEASES stable releases. Example for 1.12.0-beta.2: 1.12.0-beta.2,
1.12.0-beta.1, 1.11.1, 1.11.0, ... (10 stable releases); for 1.12.0: 1.12.0,
1.11.1, ... (its betas left out).
"""

import re
from pathlib import Path

ROOT_CHANGELOG = Path(__file__).resolve().parent.parent / "changelog"

# A user further behind sees the notes of the last 10 releases only, and the
# app before 1.11.1 shows the notes as raw text, so they must stay short
# (about 15 kB for the 10 stable releases up to 1.11.1).
STABLE_RELEASES = 10

VERSION = re.compile(r"^(\d+(?:\.\d+)*)(?:-([0-9A-Za-z.]+))?$")


def version_key(version: str) -> tuple:
    """Sort key matching compareVersions in src/features/changelog/compare-versions.ts.

    A release sorts after its pre-releases, numbers numerically, numeric
    pre-release parts before words. Example: 1.4.0-beta.5 < 1.4.0 < 1.10.0.
    """
    match = VERSION.match(version)
    if match is None:
        raise ValueError(f"not a version: {version!r}")
    main = tuple(int(part) for part in match.group(1).split("."))
    if match.group(2) is None:
        return (main, 1, ())
    pre = tuple((0, int(part), "") if part.isdigit() else (1, 0, part) for part in match.group(2).split("."))
    return (main, 0, pre)


def changelog_versions(changelog_dir: Path) -> list[str]:
    """Versions with a CHANGELOG.md in changelog_dir, newest first."""
    versions = [path.parent.name for path in changelog_dir.glob("*/CHANGELOG.md")]
    return sorted(versions, key=version_key, reverse=True)


def read_changelog(changelog_dir: Path, version: str) -> str:
    """One changelog, checked to start with its own title and to have no other one."""
    path = changelog_dir / version / "CHANGELOG.md"
    if not path.is_file():
        raise ValueError(f"{path} is missing: write the release notes first")
    text = path.read_text(encoding="utf-8").strip()
    lines = text.split("\n")
    if not lines[0].startswith(f"# Plumed {version} ("):
        raise ValueError(f'{path} must start with "# Plumed {version} (YYYY-MM-DD)", not {lines[0]!r}')
    others = [line for line in lines[1:] if line.startswith("# ")]
    if len(others) > 0:
        raise ValueError(f"{path} has other level one titles (the dialog splits on them): {others}")
    return text


def cumulative_notes(changelog_dir: Path, version: str, stable_releases: int = STABLE_RELEASES) -> str:
    """The notes for latest.json when publishing version (see the module docstring)."""
    read_changelog(changelog_dir, version)
    up_to = [v for v in changelog_versions(changelog_dir) if version_key(v) <= version_key(version)]
    releases = {v for v in up_to if "-" not in v}
    kept = []
    stables = 0
    for v in up_to:
        release, _, pre = v.partition("-")
        if pre != "" and release in releases:
            continue
        if pre == "":
            if stables == stable_releases:
                break
            stables += 1
        kept.append(v)
    return "\n\n".join(read_changelog(changelog_dir, v) for v in kept)
