from __future__ import annotations

import argparse
import subprocess

from . import ablation, comparison, leaving_regions, numbers
from .results import FIGURES, REPOSITORY, RESULTS, STUDIES


def simulate() -> None:
    subprocess.run(
        ["cargo", "build", "--release", "-p", "deadline-guard"], cwd=REPOSITORY, check=True
    )
    for study in sorted(STUDIES.glob("*.toml")):
        subprocess.run(
            [REPOSITORY / "target/release/deadline-guard", "study", study, RESULTS], check=True
        )


def main() -> None:
    parser = argparse.ArgumentParser(prog="python3 -m deadline_guard.evaluation")
    parser.add_argument("--simulate", action="store_true", help="run all studies first")
    if parser.parse_args().simulate:
        simulate()
    leaving_regions.draw()
    comparison.draw()
    ablation.draw()
    numbers.write()
    print(f"figures and numbers written to {FIGURES.relative_to(REPOSITORY)}")


if __name__ == "__main__":
    main()
