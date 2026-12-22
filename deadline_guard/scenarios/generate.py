import math
import random
from pathlib import Path

ROOT = Path(__file__).resolve().parent

CASES = {
    "equal": ([0.5, 0.5], [1, 1]),
    "loads9to1": ([0.9, 0.1], [1, 1]),
    "weights8to1": ([0.375, 0.625], [8, 1]),
}
LOADS = [0.3, 0.5, 0.7, 0.8, 0.9, 0.95]
TIMES = [0.25, 0.5, 1, 2, 4, 8, 16]
MISSING = -1

RANDOM_SCENARIOS = 200
RANDOM_SEED = 19000
FAMILIES = {
    "deterministic": "",
    "exponential": "",
    "lognormal": "distribution_cv = 2.0\n",
    "pareto2": "distribution_alpha = 3.0\n",
}


def number(value: float) -> str:
    text = f"{value:.6g}"
    return text if any(c in text for c in ".e") else f"{text}.0"


def numbers(values: list[float]) -> str:
    return "[" + ", ".join(number(value) for value in values) + "]"


def scenario(
    arrival_rates: list[float],
    times: list[list[float]],
    weights: list[float],
    service_rates: list[float] | None = None,
    family: str = "deterministic",
) -> str:
    n = len(arrival_rates)
    rows = "".join(f"    {numbers(row)},\n" for row in times)
    return (
        f"[system]\nn_queues = {n}\n\n"
        f"[arrivals]\nrates = {numbers(arrival_rates)}\n\n"
        f"[service]\nrates = {numbers(service_rates or [1] * n)}\n\n"
        f"[priorities]\nweights = {numbers(weights)}\n\n"
        f"[topology]\nswitchover_times = [\n{rows}]\n"
        f'distribution = "{family}"\n{FAMILIES[family]}'
    )


def two_configurations(case: str, load: float, time: float, family: str = "deterministic") -> str:
    shares, weights = CASES[case]
    return scenario(
        [load * share for share in shares], [[0, time], [time, 0]], weights, family=family
    )


def line(arrival_rates: list[float], weights: list[float], times: list[float], family: str) -> str:
    first_to_second, second_to_first, second_to_third, third_to_second = times
    matrix = [
        [0, first_to_second, MISSING],
        [second_to_first, 0, second_to_third],
        [MISSING, third_to_second, 0],
    ]
    return scenario(arrival_rates, matrix, weights, family=family)


def small() -> dict[str, str]:
    files = {
        f"two_{case}_time{time}": two_configurations(case, 0.8, time)
        for case in ("equal", "loads9to1")
        for time in (0.5, 2, 10)
    }
    files["two_loads9to1_time2_exponential"] = two_configurations(
        "loads9to1", 0.8, 2, "exponential"
    )
    files["two_weights8to1_time2"] = two_configurations("weights8to1", 0.8, 2)
    files["three_equal"] = line([0.25, 0.25, 0.25], [1, 1, 1], [1, 1, 1, 1], "deterministic")
    files["three_unequal_loads"] = line([0.55, 0.1, 0.1], [1, 1, 1], [1, 1, 1, 1], "deterministic")
    files["three_return_trap"] = line([0.55, 0.1, 0.1], [2, 1, 1], [0.2, 4, 1, 1], "exponential")
    files["three_bridge"] = line([0.3, 0.15, 0.3], [4, 1, 4], [1.2, 1.2, 1.2, 1.2], "exponential")
    return files


def sweep() -> dict[str, str]:
    points = [(load, 2) for load in LOADS] + [(0.8, time) for time in TIMES]
    files = {
        f"{case}_load{load}_time{time}": two_configurations(case, load, time)
        for case in CASES
        for load, time in points
    }
    for time in TIMES:
        files[f"equal_load0.8_time{time}_exponential"] = two_configurations(
            "equal", 0.8, time, "exponential"
        )
    return files


def random_scenario(index: int) -> str:
    draw = random.Random(RANDOM_SEED + index)
    n = draw.randint(4, 10)

    cycle = list(range(n))
    draw.shuffle(cycle)
    edges = {(cycle[i], cycle[(i + 1) % n]) for i in range(n)}
    edge_probability = draw.uniform(0.15, 0.6)
    for i in range(n):
        for j in range(n):
            if i != j and (i, j) not in edges and draw.random() < edge_probability:
                edges.add((i, j))

    mean_time = math.exp(draw.uniform(math.log(0.25), math.log(8)))
    times = [[0 if i == j else MISSING for j in range(n)] for i in range(n)]
    for i, j in sorted(edges):
        times[i][j] = mean_time * draw.uniform(0.5, 2)
    family = draw.choice(list(FAMILIES))

    service_rates = [1.0] * n
    if draw.random() >= 0.5:
        service_rates = [math.exp(draw.uniform(math.log(0.5), math.log(2))) for _ in range(n)]

    load = draw.uniform(0.5, 0.92)
    parts = [draw.expovariate(1) for _ in range(n)]
    shares = [max(part / sum(parts), 0.005) for part in parts]
    shares = [share / sum(shares) for share in shares]
    arrival_rates = [load * share * rate for share, rate in zip(shares, service_rates)]

    weights = [1.0] * n
    if draw.random() < 0.5:
        for i in draw.sample(range(n), draw.randint(1, max(1, n // 3))):
            weights[i] = draw.choice([2, 4, 8])
    return scenario(arrival_rates, times, weights, service_rates, family)


def main() -> None:
    sets = {
        "small": small(),
        "sweep": sweep(),
        "random": {
            f"random_{index:03d}": random_scenario(index) for index in range(RANDOM_SCENARIOS)
        },
    }
    for name, files in sets.items():
        directory = ROOT / name
        directory.mkdir(exist_ok=True)
        for stem, text in files.items():
            (directory / f"{stem}.toml").write_text(text)
        print(f"{name}: {len(files)} scenarios")


if __name__ == "__main__":
    main()
