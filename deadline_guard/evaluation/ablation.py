from __future__ import annotations

import matplotlib.pyplot as plt

from reproduce import style

from .drawing import (
    DASHED,
    GREY,
    GREY_FILL,
    GUARD_COLOR,
    GUARD_FILL,
    draw_box,
    save_at_printed_size,
    thin_box,
)
from .results import DART, DART_G, compare, load

VARIANTS = {
    "best fixed deadline": "guard+best_fixed_deadline:dart",
    "without idle position": "guard+without_idle_position:dart",
    "without T3": "guard+without_t3:dart",
    "without T2": "guard+without_t2:dart",
    "T1 passes for late jobs": "guard+t1_passes_late_jobs:dart",
    "DART may also leave": "guard+scheduler_may_leave:dart",
    "without T2 and T3": "guard+without_t2+without_t3:dart",
    "without the guard (DART)": DART,
}


def draw() -> None:
    results = load("ablation")
    style.apply()
    height = 1.50
    fig = plt.figure(figsize=(style.COLUMN_WIDTH, height))
    ax = fig.add_axes([0.338, 0.300 / height, 0.648, 1 - 0.325 / height])
    for position, scheduler in enumerate(reversed(VARIANTS.values())):
        changes = list(compare(results[scheduler], results[DART_G]).changes.values())
        colors = (GREY, GREY_FILL) if scheduler == DART else (GUARD_COLOR, GUARD_FILL)
        draw_box(ax, position, changes, 0.60, *colors, vertical=False)
    ax.axvline(0, color=style.INK, lw=0.8, ls=DASHED, zorder=1)
    ax.set_yticks(range(len(VARIANTS)))
    ax.set_yticklabels(reversed(VARIANTS))
    ax.set_ylim(-0.62, len(VARIANTS) - 0.38)
    ax.set_xlim(-5, 52)
    ax.set_xticks([0, 10, 20, 30, 40, 50])
    ax.set_xlabel("P99 increase relative to DART-G (%)", labelpad=1.5)
    thin_box(ax)
    ax.tick_params(axis="x", length=2.2, width=0.7)
    ax.tick_params(axis="y", length=0, pad=3)
    save_at_printed_size(fig, "fig_ablation")
