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
    ClassShares,
    Comparison,
    Result,
    all_scenarios,
    change,
    compare,
    load,
    load_class_shares,
    scenarios,
    split_by_weights,
)

Results = dict[str, dict[str, Result]]
Classes = dict[str, dict[str, ClassShares]]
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
    "deterministic service times": ("services0",),
}
LOCAL_CONDITIONS = {
    "local leaving condition": "guard+local_condition:dart",
    "local leaving condition with margin": "guard+local_condition+margin:dart",
}
WITHOUT_LAST_TERM = "guard+local_condition+margin+without_further_late_jobs:dart"
LOADS_9_TO_1 = [f"loads9to1_load{load}_time2" for load in ("0.7", "0.8", "0.9", "0.95")]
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


def more_than(factor: float, results: dict[str, Result], reference: dict[str, Result]) -> str:
    count = sum(results[name].p99 > factor * reference[name].p99 for name in results)
    return f"{count} of {len(results)}"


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


def baselines(results: Results, classes: Classes) -> Lines:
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
    for scheduler in (TIAN, TIAN_T, DVO, DART_G):
        factor = np.median([times_as_likely(shares) for shares in classes[scheduler].values()])
        yield (
            f"{LABELS[scheduler]}, a job of the most affected class is above the P99",
            f"{factor:.1f} times as likely as the average job (median)",
        )
    facts = all_scenarios()
    groups = split_by_weights(facts)
    for label, names in groups.items():
        comparison = compare(results[DART_G], results[ROUND_TRIP], names)
        yield f"DART-G against round trip, {label}", comparison.counts
    names = groups["different weights"]
    label = "classes with the largest weight, different weights"
    of_all = [share_of_largest_weight(facts[n].weights, classes[DART][n].jobs) for n in names]
    yield f"{label}, share of all jobs", spread(of_all)
    for scheduler in (ROUND_TRIP, DART, DART_G):
        shares = classes[scheduler]
        above_p99 = [
            share_of_largest_weight(facts[n].weights, shares[n].jobs_above_p99) for n in names
        ]
        yield f"{label}, share of the jobs above the P99, {LABELS[scheduler]}", spread(above_p99)


def times_as_likely(shares: ClassShares) -> float:
    return max(above / jobs for jobs, above in zip(shares.jobs, shares.jobs_above_p99))


def share_of_largest_weight(weights: Iterable[float], shares: Iterable[float]) -> float:
    weights = list(weights)
    largest = max(weights)
    return 100.0 * sum(share for weight, share in zip(weights, shares) if weight == largest)


def shares_by_group(results: Results) -> Iterator[tuple[float, str]]:
    facts = all_scenarios()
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
    for scheduler, label in ((OLDEST_FIRST, "oldest first"), (DART, "DART")):
        share = np.median([result.reconfiguring for result in results[scheduler].values()])
        yield f"{label}, median share of time for reconfigurations", f"{100.0 * share:.0f}%"
    slower = more_than(60, results[OLDEST_FIRST], results[DART])
    yield "oldest first, P99 more than 60 times the P99 of DART", slower


def dart(results: Results) -> Lines:
    comparison = compare(results[DART_G], results[DART])
    yield "all", reductions(comparison)
    yield "P99 increase where worse", worse_instances(comparison)
    sets = {key: list(scenarios(key)) for key in SCENARIO_SETS}
    for label, names in (sets | split_by_weights(all_scenarios())).items():
        yield label, reductions(compare(results[DART_G], results[DART], names))


def mdp(two: Results, three: Results) -> Lines:
    for label, results in (("two configurations", two), ("three configurations", three)):
        names = list(results[MDP])
        above = [-below(results, DART_G, MDP, name) for name in names]
        yield f"{label}, DART-G above the MDP policy", spread(above)
        yield f"{label}, DART-G below DART", spread(below(results, DART_G, DART, n) for n in names)
        yield f"{label}, gap closed", spread(gap_closed(results, name) for name in names)


def sweep(results: Results, classes: Classes) -> Lines:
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
    for name in LOADS_9_TO_1:
        low_load = classes[DART][name].jobs_above_p99[1]
        guard, best = (classes[scheduler][name].jobs_above_p99[0] for scheduler in (DART_G, MDP))
        yield (
            f"{name}, share of the jobs above the P99",
            f"low-load class {percent(100.0 * low_load)} with DART, "
            f"high-load class {percent(100.0 * guard)} with DART-G "
            f"and {percent(100.0 * best)} with the MDP policy",
        )
    best = {name: below(results, MDP, DART, name) for name in results[MDP]}
    yield "MDP policy not below DART", ", ".join(name for name in best if best[name] <= 0)
    closed = [gap_closed(results, name) for name in best if best[name] >= 3]
    yield f"gap closed where the MDP policy is 3% below DART, {len(closed)} points", spread(closed)
    above = {name: -below(results, DART_G, MDP, name) for name in best if best[name] > 0}
    farthest = max(above, key=above.get)
    yield "largest distance to the MDP policy", f"{percent(above[farthest])} ({farthest})"


def another_scheduler(results: Results) -> Lines:
    facts = all_scenarios()
    comparison = compare(results[ROUND_TRIP_G], results[ROUND_TRIP])
    yield "round trip, with the guard against without", comparison.counts
    equal = sum(facts[name].equal_weights for name in comparison.worse)
    yield "equal weights where worse", f"{equal} of {len(comparison.worse)}"
    stress = scenarios("stress")
    for scheduler, label in ((ROUND_TRIP, "round trip"), (ROUND_TRIP_G, "with the guard")):
        yield f"{label} against DART, stress", increases(
            compare(results[scheduler], results[DART], stress)
        )
    removed = []
    for name in stress:
        plain, guarded, reference = (results[s][name].p99 for s in (ROUND_TRIP, ROUND_TRIP_G, DART))
        removed.append(100.0 * (plain - guarded) / (plain - reference))
    yield "share of the difference removed by the guard, stress", spread(removed)
    for label, names in split_by_weights(facts).items():
        comparison = compare(results[DART_G], results[ROUND_TRIP_G], names)
        yield f"DART-G against the round trip with the guard, {label}", reductions(comparison)


def long_reconfigurations(results: Results) -> Lines:
    facts = scenarios("random")
    by_time = sorted(facts, key=lambda name: facts[name].mean_time)
    half = len(by_time) // 2
    for group, names in (("shortest", by_time[:half]), ("longest", by_time[half:])):
        comparison = compare(results[DART_G], results[DART], names)
        label = f"{len(names)} random instances with the {group} mean reconfiguration times"
        yield f"{label}, DART-G against DART", comparison.counts
        if comparison.worse:
            yield "P99 increase where worse", worse_instances(comparison)
    equal = split_by_weights(facts)["equal weights"]
    comparison = compare(results[DART_G], results[ROUND_TRIP], equal)
    yield "random instances with equal weights, DART-G against round trip", comparison.counts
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
        slower = more_than(16, results[scheduler], results[DART_G])
        yield f"{label}, P99 more than 16 times the P99 of DART-G", slower
    comparison = compare(all_instances[WITHOUT_LAST_TERM], all_instances[DART_G])
    yield "without the last term and with margin, against DART-G", increases(comparison)
    for label, scheduler in VARIANTS.items():
        yield f"{label}, against DART-G", increases(compare(results[scheduler], results[DART_G]))
    without_both = results[VARIANTS["without T2 and T3"]]
    yield "without T2 and T3, against DART", compare(without_both, results[DART]).counts


def percentiles_and_mean(results: Results, two: Results, three: Results, targets: Results) -> Lines:
    for field, label in (("p99", "P99"), ("p90", "P90"), ("mean", "mean"), ("p999", "P99.9")):
        changes = field_changes(results, DART_G, field)
        yield f"{label} of DART-G relative to DART", spread(changes.values())
    of_guard = field_changes(results, DART_G, "p999")
    largest = max(of_guard, key=of_guard.get)
    yield "largest P99.9 increase", f"{percent(of_guard[largest])} ({largest})"
    of_mdp = field_changes(two, MDP, "p999") | field_changes(three, MDP, "p999")
    yield f"P99.9 of the MDP policy relative to DART, {largest}", percent(of_mdp[largest])
    yield "P99.9 of the MDP policy relative to DART", spread(of_mdp.values())
    for label, (scheduler, field) in TARGETS.items():
        changes = field_changes(targets, scheduler, field)
        yield f"{label} relative to DART", spread(changes.values())
        yield f"{label} below DART", count_below(changes)
        yield f"P99 below DART, {label}", count_below(field_changes(targets, scheduler, "p99"))


def count_below(changes: dict[str, float]) -> str:
    return f"{sum(change < 0 for change in changes.values())} of {len(changes)}"


def field_changes(results: Results, scheduler: str, field: str) -> dict[str, float]:
    return {
        name: change(getattr(result, field), getattr(results[DART][name], field))
        for name, result in results[scheduler].items()
    }


def write() -> None:
    comparison, variants = load("comparison"), load("ablation")
    classes = load_class_shares("comparison")
    two, three = load("mdp_two_configurations"), load("mdp_three_configurations")
    sections = {
        "Leaving regions": leaving_regions(),
        "Comparison with the baselines": baselines(comparison, classes),
        "Oldest first": oldest_first(variants),
        "Comparison with DART": dart(comparison),
        "Comparison with the MDP policy": mdp(two, three),
        "Load and reconfiguration time": sweep(load("sweep"), load_class_shares("sweep")),
        "Guard with another scheduler": another_scheduler(comparison),
        "Long reconfigurations": long_reconfigurations(comparison),
        "Arrivals and service times": arrivals_and_services(load("arrivals_and_services")),
        "Ablation": ablation(variants, comparison),
        "Other percentiles and the mean": percentiles_and_mean(
            comparison, two, three, load("percentiles")
        ),
    }
    text = "# Numbers of the evaluation\n"
    for title, lines in sections.items():
        text += f"\n## {title}\n\n| Quantity | Value |\n|---|---|\n"
        text += "".join(f"| {quantity} | {value} |\n" for quantity, value in lines)
    FIGURES.mkdir(parents=True, exist_ok=True)
    (FIGURES / "numbers.md").write_text(text)
