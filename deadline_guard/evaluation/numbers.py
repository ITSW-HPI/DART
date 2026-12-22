from __future__ import annotations

from collections.abc import Iterable, Iterator

import numpy as np

from .ablation import VARIANTS
from .leaving_regions import SCENARIOS, load_regions
from .results import (
    BASELINES,
    DART,
    DART_G,
    DVO,
    FIGURES,
    LABELS,
    MDP,
    OLDEST_FIRST,
    ROUND_TRIP,
    ROUND_TRIP_G,
    SCENARIO_SETS,
    TIAN,
    TIAN_T,
    Comparison,
    Result,
    change,
    compare,
    load,
    scenarios,
)

Results = dict[str, dict[str, Result]]
Lines = Iterator[tuple[str, str]]

DISTRIBUTIONS = {
    "interarrival times with a standard deviation of two or four times the mean": (
        "arrivals2",
        "arrivals4",
    ),
    "service times with a standard deviation of twice the mean, alone or with interarrival times": (
        "services2",
        "both2",
    ),
    "constant service times": ("services0",),
}
LOCAL_CONDITIONS = {
    "local leaving condition": "guard+local_condition:dart",
    "local leaving condition with margin": "guard+local_condition+margin:dart",
}
WITHOUT_LAST_TERM = "guard+local_condition+margin+without_further_late_jobs:dart"
TARGETS = {
    "P99.9 with risk 0.001": ("guard+risk=0.001:dart", "p999"),
    "P95 with risk 0.05": ("guard+risk=0.05:dart", "p95"),
}


def percent(value: float) -> str:
    return f"{round(value, 1) + 0.0:.1f}%"


def spread(values: Iterable[float]) -> str:
    values = list(values)
    middle, low, high = (percent(value) for value in (np.median(values), min(values), max(values)))
    return f"median {middle}, from {low} to {high}"


def reductions(comparison: Comparison) -> str:
    return f"{comparison.counts}; P99 reduction {spread(comparison.reductions)}"


def increases(comparison: Comparison) -> str:
    return f"{comparison.counts}; P99 increase {spread(comparison.changes.values())}"


def worse_instances(comparison: Comparison) -> str:
    return ", ".join(f"{name} {percent(comparison.changes[name])}" for name in comparison.worse)


def unstable(results: dict[str, Result]) -> str:
    return f"{sum(not result.stable for result in results.values())} of {len(results)}"


def below(results: Results, scheduler: str, reference: str, name: str) -> float:
    return -change(results[scheduler][name].p99, results[reference][name].p99)


def gap_closed(results: Results, name: str) -> float:
    dart, guard, mdp = (results[scheduler][name].p99 for scheduler in (DART, DART_G, MDP))
    return 100.0 * (dart - guard) / (dart - mdp)


def leaving_regions() -> Lines:
    for scenario in SCENARIOS:
        current, other, mdp, guard = load_regions(scenario)
        for policy, leaves in (("MDP policy", mdp), ("guard", guard)):
            starts = other[np.argmax(leaves[0])]
            stops = current[np.argmin(leaves.any(axis=1))]
            yield f"{scenario}, {policy}", f"leaves from {starts:.2f} D, stops at {stops:.2f} D"


def baselines(results: Results) -> Lines:
    lowest = [
        min(LABELS, key=lambda name: results[name][scenario].p99) for scenario in results[DART]
    ]
    yield "lowest P99", ", ".join(f"{LABELS[name]} {lowest.count(name)}" for name in LABELS)
    for scheduler in BASELINES:
        comparison = compare(results[DART_G], results[scheduler])
        yield f"DART-G against {LABELS[scheduler]}", reductions(comparison)
        if scheduler in (TIAN, TIAN_T):
            yield "P99 increase where worse", worse_instances(comparison)
    lowest_share, group = min(shares_by_group(results))
    yield "lowest share of better instances in a group", f"{percent(lowest_share)} ({group})"


def shares_by_group(results: Results) -> Iterator[tuple[float, str]]:
    facts = {name: fact for key in SCENARIO_SETS for name, fact in scenarios(key).items()}
    groups: dict[str, list[str]] = {}
    for name, fact in facts.items():
        groups.setdefault(f"{fact.configurations} configurations", []).append(name)
    for field, label in (("load", "load"), ("mean_time", "mean reconfiguration time")):
        values = {name: getattr(fact, field) for name, fact in facts.items()}
        quartiles = np.percentile(list(values.values()), [25, 50, 75])
        for name, value in values.items():
            quarter = np.searchsorted(quartiles, value) + 1
            groups.setdefault(f"{label}, quarter {quarter}", []).append(name)
    for scheduler in (DVO, TIAN, TIAN_T):
        better = set(compare(results[DART_G], results[scheduler]).better)
        for group, names in groups.items():
            share = 100.0 * len(better.intersection(names)) / len(names)
            yield share, f"{LABELS[scheduler]}, {group}"


def oldest_first(results: Results) -> Lines:
    yield "oldest first, unstable", unstable(results[OLDEST_FIRST])
    for scheduler, label in ((OLDEST_FIRST, "oldest first"), (DART, "DART")):
        share = np.median([result.reconfiguring for result in results[scheduler].values()])
        yield f"{label}, median share of time for reconfigurations", f"{100.0 * share:.0f}%"


def dart(results: Results) -> Lines:
    for key in SCENARIO_SETS:
        yield key, reductions(compare(results[DART_G], results[DART], scenarios(key)))
    facts = scenarios("random")
    comparison = compare(results[DART_G], results[DART], facts)
    yield "P99 increase where worse", worse_instances(comparison)
    exponential = [name for name in comparison.worse if facts[name].family == "exponential"]
    yield "exponential times where worse", f"{len(exponential)} of {len(comparison.worse)}"


def mdp(two: Results, three: Results) -> Lines:
    for label, results in (("two configurations", two), ("three configurations", three)):
        names = list(results[MDP])
        above = [-below(results, DART_G, MDP, name) for name in names]
        yield f"{label}, DART-G above the MDP policy", spread(above)
        yield f"{label}, DART-G below DART", spread(below(results, DART_G, DART, n) for n in names)
        yield f"{label}, gap closed", spread(gap_closed(results, name) for name in names)


def sweep(results: Results) -> Lines:
    yield "DART-G against DART", compare(results[DART_G], results[DART]).counts
    for case in ("loads9to1", "weights8to1", "equal"):
        for scheduler, label in ((DART_G, "DART-G"), (MDP, "MDP policy")):
            names = [name for name in results[scheduler] if name.startswith(case)]
            values = [below(results, scheduler, DART, name) for name in names]
            yield f"{case}, {label} below DART", spread(values)
    for name in (
        "loads9to1_load0.3_time2",
        "loads9to1_load0.95_time2",
        "equal_load0.8_time16",
        "equal_load0.8_time16_exponential",
    ):
        guard, best = (below(results, scheduler, DART, name) for scheduler in (DART_G, MDP))
        yield f"{name}, below DART", f"DART-G {percent(guard)}, MDP policy {percent(best)}"
    best = {name: below(results, MDP, DART, name) for name in results[MDP]}
    yield "MDP policy not below DART", ", ".join(name for name in best if best[name] <= 0)
    closed = [gap_closed(results, name) for name in best if best[name] >= 3]
    yield f"gap closed where the MDP policy is 3% below DART, {len(closed)} points", spread(closed)
    above = {name: -below(results, DART_G, MDP, name) for name in best if best[name] > 0}
    farthest = max(above, key=above.get)
    yield "largest distance to the MDP policy", f"{percent(above[farthest])} ({farthest})"


def round_trip(results: Results) -> Lines:
    stress = scenarios("stress")
    for scheduler, label in ((ROUND_TRIP, "round trip"), (ROUND_TRIP_G, "with the guard")):
        yield f"{label}, against DART", compare(results[scheduler], results[DART]).counts
        yield f"{label}, stress", increases(compare(results[scheduler], results[DART], stress))
    removed = []
    for name in stress:
        plain, guarded, reference = (results[s][name].p99 for s in (ROUND_TRIP, ROUND_TRIP_G, DART))
        removed.append(100.0 * (plain - guarded) / (plain - reference))
    yield "share of the difference removed by the guard, stress", spread(removed)
    comparison = compare(results[DART_G], results[ROUND_TRIP_G], stress)
    yield "DART-G against the round trip with the guard, stress", reductions(comparison)


def random_instances(results: Results) -> Lines:
    facts = scenarios("random")
    different = [name for name, fact in facts.items() if not fact.equal_weights]
    equal = [name for name, fact in facts.items() if fact.equal_weights]
    yield "different weights", compare(results[DART_G], results[ROUND_TRIP], different).counts
    comparison = compare(results[DART_G], results[ROUND_TRIP], equal)
    yield "equal weights", comparison.counts
    median = np.median([facts[name].mean_time for name in equal])
    slow = sum(facts[name].mean_time > median for name in comparison.worse)
    yield "times above the median where worse", f"{slow} of {len(comparison.worse)}"


def arrivals_and_services(results: Results) -> Lines:
    for label, suffixes in DISTRIBUTIONS.items():
        names = [name for name in results[DART_G] if name.endswith(suffixes)]
        comparison = compare(results[DART_G], results[DART], names)
        yield label, comparison.counts
        if comparison.worse:
            yield "P99 increase where worse", worse_instances(comparison)


def ablation(results: Results, all_instances: Results) -> Lines:
    for label, scheduler in LOCAL_CONDITIONS.items():
        yield f"{label}, unstable", unstable(results[scheduler])
    without_last_term = all_instances[WITHOUT_LAST_TERM]
    yield "without the last term and with margin, unstable", unstable(without_last_term)
    comparison = compare(without_last_term, all_instances[DART_G])
    yield "without the last term and with margin, against DART-G", increases(comparison)
    for label, scheduler in VARIANTS.items():
        yield f"{label}, against DART-G", increases(compare(results[scheduler], results[DART_G]))
    without_both = results[VARIANTS["without T2 and T3"]]
    yield "without T2 and T3, against DART", compare(without_both, results[DART]).counts


def percentiles_and_mean(results: Results, two: Results, three: Results, targets: Results) -> Lines:
    for field, label in (("p999", "P99.9"), ("mean", "mean")):
        for key in SCENARIO_SETS:
            changes = field_changes(results, DART_G, field, scenarios(key))
            yield f"{label} of DART-G relative to DART, {key}", spread(changes)
    changes = [value for group in (two, three) for value in field_changes(group, MDP, "p999")]
    yield "P99.9 of the MDP policy relative to DART", spread(changes)
    yield "P99.9 of the MDP policy above DART", f"{sum(c > 0 for c in changes)} of {len(changes)}"
    for label, (scheduler, field) in TARGETS.items():
        changes = field_changes(targets, scheduler, field)
        yield f"{label} relative to DART", spread(changes)
        yield f"{label} below DART", f"{sum(c < 0 for c in changes)} of {len(changes)}"


def field_changes(
    results: Results, scheduler: str, field: str, names: Iterable[str] | None = None
) -> list[float]:
    names = results[scheduler] if names is None else names
    pairs = [(results[scheduler][name], results[DART][name]) for name in names]
    return [change(getattr(a, field), getattr(b, field)) for a, b in pairs]


def write() -> None:
    comparison, variants = load("comparison"), load("ablation")
    two, three = load("mdp_two_configurations"), load("mdp_three_configurations")
    sections = {
        "Leaving regions": leaving_regions(),
        "Comparison with the baselines": baselines(comparison),
        "Oldest first": oldest_first(variants),
        "Comparison with DART": dart(comparison),
        "Comparison with the MDP policy": mdp(two, three),
        "Load and reconfiguration time": sweep(load("sweep")),
        "Round trip with the guard": round_trip(comparison),
        "DART-G against the round trip on random instances": random_instances(comparison),
        "Arrivals and service times": arrivals_and_services(load("arrivals_and_services")),
        "Ablation": ablation(variants, comparison),
        "Other percentiles and the mean": percentiles_and_mean(
            comparison, two, three, load("percentiles")
        ),
    }
    text = "# Numbers in the letter\n"
    for title, lines in sections.items():
        text += f"\n## {title}\n\n| Quantity | Value |\n|---|---|\n"
        text += "".join(f"| {quantity} | {value} |\n" for quantity, value in lines)
    FIGURES.mkdir(parents=True, exist_ok=True)
    (FIGURES / "numbers.md").write_text(text)
