from __future__ import annotations

import matplotlib.pyplot as plt
import numpy as np
from matplotlib.lines import Line2D

from reproduce import style

from .drawing import (
    DASHED,
    DOTTED,
    GREY,
    GUARD_COLOR,
    GUARD_FILL,
    draw_box,
    save_at_printed_size,
    thin_box,
)
from .results import (
    BASELINES,
    DART,
    DART_G,
    LABELS,
    MDP,
    SCENARIO_SETS,
    Comparison,
    Result,
    change,
    compare,
    load,
    scenarios,
)

CASES = {
    "loads9to1": ("loads 9:1", "#A23B2A"),
    "weights8to1": ("weights 8:1", "#1F3A5F"),
    "equal": ("equal loads", "#B58432"),
}
LOADS = ("0.3", "0.5", "0.7", "0.8", "0.9", "0.95")


def reduction_boxes(ax, groups: dict[str, Comparison]) -> None:
    for position, comparison in enumerate(groups.values()):
        draw_box(ax, position, comparison.reductions, 0.5, GUARD_COLOR, GUARD_FILL, vertical=True)
    ax.set_xlim(-0.6, len(groups) - 0.4)
    ax.set_xticks(range(len(groups)))
    ax.set_xticklabels(groups)


def reduction(sweep: dict[str, dict[str, Result]], scheduler: str, name: str) -> float:
    if name not in sweep[scheduler]:
        return np.nan
    return -change(sweep[scheduler][name].p99, sweep[DART][name].p99)


def load_lines(ax, sweep: dict[str, dict[str, Result]]) -> None:
    for case, (_, color) in CASES.items():
        names = [f"{case}_load{value}_time2" for value in LOADS]
        loads = [float(value) for value in LOADS]
        guard = [reduction(sweep, DART_G, name) for name in names]
        mdp = [reduction(sweep, MDP, name) for name in names]
        mdp = [value if value > 0 else np.nan for value in mdp]
        ax.plot(loads, mdp, color=color, lw=1.2, ls=DOTTED, zorder=3)
        ax.plot(loads, guard, color=color, lw=1.4, zorder=4, solid_joinstyle="round")
    ax.set_xlim(0.26, 0.99)
    ax.set_xticks([0.3, 0.5, 0.7, 0.9])


def draw() -> None:
    results = load("comparison")
    style.apply()
    fig = plt.figure(figsize=(2 * style.COLUMN_WIDTH + 0.16, 1.80))
    axes = [fig.add_axes([left, 0.300, 0.262, 0.550]) for left in (0.060, 0.394, 0.730)]

    against = {LABELS[name]: compare(results[DART_G], results[name]) for name in BASELINES}
    by_set = {
        name: compare(results[DART_G], results[DART], scenarios(name)) for name in SCENARIO_SETS
    }
    reduction_boxes(axes[0], against)
    reduction_boxes(axes[1], by_set)
    load_lines(axes[2], load("sweep"))

    axes[0].axhline(0, color=style.INK, lw=0.7, zorder=1)
    for ax in axes[1:]:
        ax.axhline(0, color=style.INK, lw=0.8, ls=DASHED, zorder=1)
    panels = [
        ("(a)", "compared scheduler", (-42, 92), [-40, 0, 40, 80]),
        ("(b)", "instance set", (-12, 44), [0, 20, 40]),
        ("(c)", r"load $\rho$", (-4, 62), [0, 20, 40, 60]),
    ]
    for ax, (letter, label, limits, ticks) in zip(axes, panels):
        ax.set_xlabel(label, labelpad=2)
        ax.set_ylabel("P99 reduction (%)", labelpad=1.5)
        ax.set_ylim(*limits)
        ax.set_yticks(ticks)
        thin_box(ax)
        ax.tick_params(axis="both", length=2.2, width=0.7)
        position = ax.get_position()
        centre = (position.x0 + position.x1) / 2
        fig.text(centre, 0.008, letter, ha="center", va="bottom", fontsize=7.4, fontweight="bold")

    handles = [
        Line2D([], [], color=GREY, lw=1.4, label="DART-G"),
        Line2D([], [], color=GREY, lw=1.2, ls=DOTTED, label="MDP policy"),
        Line2D([], [], color=style.INK, lw=0.8, ls=DASHED, label="DART"),
        *(Line2D([], [], color=color, lw=1.8, label=label) for label, color in CASES.values()),
    ]
    settings = {**style.LEGEND_KW, "handlelength": 1.9, "columnspacing": 1.6}
    style.frame(
        fig.legend(
            handles=handles, loc="upper center", bbox_to_anchor=(0.5, 0.997), ncol=6, **settings
        )
    )
    save_at_printed_size(fig, "fig_sweep")
