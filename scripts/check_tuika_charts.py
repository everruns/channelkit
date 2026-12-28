"""Offline contract comparison against a local everruns/tuika checkout."""
import difflib
from pathlib import Path
import re
import subprocess
import sys


def contract(root):
    source = (root / "chart_spec.rs").read_text()
    # Only Channelkit exports JSON Schema. Normalize derive wrapping with rustfmt.
    source = source.replace("schemars::JsonSchema, ", "")
    source = re.sub(r"^ *#\[schemars\(.*\)\]\n", "", source, flags=re.MULTILINE)
    return subprocess.run(
        ["rustfmt", "--edition", "2024", "--emit", "stdout"],
        input=source, text=True, capture_output=True, check=True,
    ).stdout


def compare(left, right):
    if left != right:
        print("".join(difflib.unified_diff(
            left.splitlines(True), right.splitlines(True), "channelkit", "tuika"
        )))
        raise SystemExit("ChartSpec v1 drift")


if __name__ == "__main__":
    here = Path(__file__).resolve().parents[1] / "crates/channelkit/src"
    there = Path(sys.argv[1]) / "crates/tuika-charts/src"
    compare(contract(here), contract(there))
    compare((here / "chart_cases.json").read_text(), (there / "chart_cases.json").read_text())
    print("ChartSpec v1 definitions, validation and fixtures match")
