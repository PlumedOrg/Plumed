"""CI workflow regressions: python -m unittest discover -s scripts -p 'test_*.py'

Dry CI builds compile Rust with ../resources/grammalecte/**/* required by
src-tauri/tauri.conf.json. Reusable builds must fetch Grammalecte for dry runs too.
"""

import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD_WORKFLOWS = ("build-linux.yml", "build-windows.yml", "build-macos.yml")
GRAMMALECTE_STEP = "- name: Download Grammalecte (grammar step)"


def named_step(workflow: str, name: str) -> str | None:
    """Return one step and its indented body, up to the next step at the same level."""
    lines = workflow.splitlines()
    for index, line in enumerate(lines):
        if line.strip() != name:
            continue
        indent = len(line) - len(line.lstrip())
        body = [line]
        for following in lines[index + 1 :]:
            following_indent = len(following) - len(following.lstrip())
            if following.strip().startswith("- name:") and following_indent == indent:
                break
            body.append(following)
        return "\n".join(body)
    return None


def step_condition(step: str) -> str | None:
    """Return the step's if: line, whatever expression it contains."""
    for line in step.splitlines():
        stripped = line.strip()
        if stripped.startswith("if:"):
            return stripped
    return None


class WorkflowTest(unittest.TestCase):
    def test_grammalecte_is_fetched_for_dry_and_release_builds(self):
        for filename in BUILD_WORKFLOWS:
            with self.subTest(workflow=filename):
                workflow = (ROOT / ".github" / "workflows" / filename).read_text(encoding="utf-8")
                step = named_step(workflow, GRAMMALECTE_STEP)
                self.assertIsNotNone(step, f"{filename} has no Grammalecte download step")
                self.assertIn("run: bash scripts/fetch-grammalecte.sh", step)
                self.assertIsNone(
                    step_condition(step),
                    f"{filename} can skip Grammalecte even though the Rust build requires its resources",
                )

    def test_a_dry_mode_condition_is_detected(self):
        step = "\n".join(
            (
                GRAMMALECTE_STEP,
                "  if: ${{ inputs.dry == false }}",
                "  run: bash scripts/fetch-grammalecte.sh",
            )
        )
        self.assertEqual(step_condition(step), "if: ${{ inputs.dry == false }}")


if __name__ == "__main__":
    unittest.main()
