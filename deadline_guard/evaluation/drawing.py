from __future__ import annotations

import matplotlib.pyplot as plt
import numpy as np
from matplotlib.patches import Rectangle

from reproduce import style

from .results import FIGURES

GUARD_COLOR = "#2F7D4F"
GUARD_FILL = "#A9CDB6"
GREY = "#6B6B6B"
GREY_FILL = "#DADADA"
DASHED = (0, (4, 2))
DOTTED = (0, (1, 1.1))


def draw_box(
    ax, position: float, values: list[float], width: float, edge: str, fill: str, vertical: bool
) -> None:
    low, (q1, q2, q3), high = min(values), np.percentile(values, [25, 50, 75]), max(values)

    def line(across: tuple[float, float], along: tuple[float, float], **settings) -> None:
        ax.plot(
            *((across, along) if vertical else (along, across)), solid_capstyle="butt", **settings
        )

    whisker = dict(color=edge, lw=1.0, zorder=3)
    for start, end in ((low, q1), (q3, high)):
        line((position, position), (start, end), **whisker)
    for end in (low, high):
        line((position - 0.22 * width, position + 0.22 * width), (end, end), **whisker)
    corner, size = (position - width / 2, q1), (width, q3 - q1)
    if not vertical:
        corner, size = corner[::-1], size[::-1]
    ax.add_patch(Rectangle(corner, *size, facecolor=fill, edgecolor=edge, lw=1.0, zorder=4))
    line((position - width / 2, position + width / 2), (q2, q2), color=style.INK, lw=1.4, zorder=5)


def thin_box(ax) -> None:
    style.box(ax, log_y=False)
    for spine in ax.spines.values():
        spine.set_linewidth(0.8)


def save_at_printed_size(fig, name: str) -> None:
    FIGURES.mkdir(parents=True, exist_ok=True)
    fig.savefig(FIGURES / f"{name}.pdf")
    fig.savefig(FIGURES / f"{name}.png", dpi=300)
    plt.close(fig)
