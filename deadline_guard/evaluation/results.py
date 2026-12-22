from __future__ import annotations

import csv
import tomllib
from collections.abc import Iterable
from pathlib import Path
from typing import NamedTuple

import numpy as np

PACKAGE = Path(__file__).resolve().parents[1]
REPOSITORY = PACKAGE.parent
STUDIES = PACKAGE / "studies"
RESULTS = PACKAGE / "results"
FIGURES = PACKAGE / "figures"

DART = "dart"
TIAN = "tian"
TIAN_T = "tian_transit"
DVO = "dvo"
ROUND_TRIP = "round_trip"
OLDEST_FIRST = "oldest_first"
MDP = "mdp"
DART_G = "guard:dart"
ROUND_TRIP_G = "guard:round_trip"

BASELINES = (DART, TIAN, TIAN_T, DVO, ROUND_TRIP)
LABELS = {
    DART: "DART",
    TIAN: "Tian",
    TIAN_T: "Tian-T",
    DVO: "DVO",
    ROUND_TRIP: "round trip",
    DART_G: "DART-G",
}

SCENARIO_SETS = {
    "small": PACKAGE / "scenarios" / "small",
    "stress": REPOSITORY / "scenarios" / "stress",
    "further": REPOSITORY / "scenarios" / "generalization",
    "random": PACKAGE / "scenarios" / "random",
}


class Result(NamedTuple):
    stable: bool
    deadline: float
    mean: float
    p95: float
    p99: float
    p99_ci95: float
    p999: float
    p999_ci95: float
    reconfiguring: float


class Scenario(NamedTuple):
    configurations: int
    load: float
    mean_time: float
    equal_weights: bool
    family: str


class Comparison(NamedTuple):
    better: list[str]
    neither: list[str]
    worse: list[str]
    changes: dict[str, float]

    @property
    def reductions(self) -> list[float]:
        return [-change for change in self.changes.values()]

    @property
    def counts(self) -> str:
        better, neither, worse = len(self.better), len(self.neither), len(self.worse)
        return f"better {better}, neither {neither}, worse {worse} of {len(self.changes)}"


def load(study: str) -> dict[str, dict[str, Result]]:
    results: dict[str, dict[str, Result]] = {}
    with open(RESULTS / f"{study}.csv") as file:
        for row in csv.DictReader(file):
            values = [float(row[field] or "nan") for field in Result._fields[1:]]
            results.setdefault(row["scheduler"], {})[row["scenario"]] = Result(
                row["stable"] == "true", *values
            )
    return results


def scenarios(name: str) -> dict[str, Scenario]:
    return {path.stem: read_scenario(path) for path in sorted(SCENARIO_SETS[name].rglob("*.toml"))}


def read_scenario(path: Path) -> Scenario:
    data = tomllib.loads(path.read_text())
    arrival_rates, service_rates = data["arrivals"]["rates"], data["service"]["rates"]
    weights = data["priorities"]["weights"]
    times = [time for row in data["topology"]["switchover_times"] for time in row if time > 0]
    return Scenario(
        configurations=len(weights),
        load=sum(arrival / service for arrival, service in zip(arrival_rates, service_rates)),
        mean_time=float(np.mean(times)),
        equal_weights=len(set(weights)) == 1,
        family=data["topology"].get("distribution", "deterministic"),
    )


def change(value: float, reference: float) -> float:
    return 100.0 * (value / reference - 1.0)


def compare(
    results: dict[str, Result],
    reference: dict[str, Result],
    names: Iterable[str] | None = None,
) -> Comparison:
    comparison = Comparison([], [], [], {})
    for name in results if names is None else names:
        a, b = results[name], reference[name]
        margin = a.p99_ci95 + b.p99_ci95
        if not a.stable or a.p99 - b.p99 > margin:
            comparison.worse.append(name)
        elif a.p99 - b.p99 < -margin:
            comparison.better.append(name)
        else:
            comparison.neither.append(name)
        comparison.changes[name] = change(a.p99, b.p99)
    return comparison
