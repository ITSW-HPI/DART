from __future__ import annotations

import matplotlib.pyplot as plt
import numpy as np
from matplotlib.patches import Polygon
from matplotlib.ticker import FuncFormatter

from reproduce import style

from .drawing import GREY, GREY_FILL, GUARD_COLOR
from .results import FIGURES, RESULTS

SCENARIOS = ("equal_load0.8_time2", "weights8to1_load0.8_time2")
MDP_EDGE = "#4A4A4A"
SMOOTHING_CELLS = 2.0


def load_regions(scenario: str) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    data = np.genfromtxt(RESULTS / "leaving_regions" / f"{scenario}.csv", delimiter=",", names=True)
    current, other = np.unique(data["current"]), np.unique(data["other"])
    mdp = data["mdp"].reshape(len(current), len(other)) == 1
    guard = data["guard"].reshape(len(current), len(other)) == 1
    return current, other, mdp, guard


def smoothed(mask: np.ndarray) -> np.ndarray:
    radius = int(3 * SMOOTHING_CELLS + 0.5)
    kernel = np.exp(-0.5 * (np.arange(-radius, radius + 1) / SMOOTHING_CELLS) ** 2)
    kernel /= kernel.sum()
    values = np.pad(mask.astype(float), radius, mode="edge")
    for axis in (0, 1):
        values = np.apply_along_axis(np.convolve, axis, values, kernel, mode="valid")
    return values


def cell_edges(centres: np.ndarray) -> np.ndarray:
    first, last = 1.5 * centres[0] - 0.5 * centres[1], 1.5 * centres[-1] - 0.5 * centres[-2]
    return np.concatenate(([first], (centres[:-1] + centres[1:]) / 2, [last]))


def intervals(row: np.ndarray) -> list[tuple[int, int]]:
    steps = np.diff(np.concatenate(([0], row.astype(int), [0])))
    return list(zip(np.flatnonzero(steps == 1), np.flatnonzero(steps == -1)))


def without_steps(points: list[tuple[float, float]]) -> list[tuple[float, float]]:
    line, start = [], 0
    while start < len(points):
        end = start
        while end + 1 < len(points) and points[end + 1][0] == points[start][0]:
            end += 1
        line.append((points[start][0], (points[start][1] + points[end][1]) / 2))
        start = end + 1
    return line


def outlines(mask: np.ndarray, x: np.ndarray, y: np.ndarray) -> list[np.ndarray]:
    x_edges, y_edges = cell_edges(x), cell_edges(y)
    rows = [intervals(row) for row in mask]
    polygons, first = [], 0
    while first < len(rows):
        if not rows[first]:
            first += 1
            continue
        end = first
        while end < len(rows) and rows[end]:
            end += 1
        band = range(first, end)
        if all(len(rows[k]) == 1 for k in band):
            left = without_steps([(x_edges[rows[k][0][0]], y[k]) for k in band])
            right = without_steps([(x_edges[rows[k][0][1]], y[k]) for k in band])
            low, high = y_edges[first], y_edges[end]
            polygons.append(
                np.array(
                    [(left[0][0], low), *left, (left[-1][0], high)]
                    + [(right[-1][0], high), *right[::-1], (right[0][0], low)]
                )
            )
        else:
            for k in band:
                for start, stop in rows[k]:
                    (x0, x1), (y0, y1) = x_edges[[start, stop]], y_edges[[k, k + 1]]
                    polygons.append(np.array([(x0, y0), (x1, y0), (x1, y1), (x0, y1)]))
        first = end
    return polygons


def draw() -> None:
    style.apply()
    fig, axes = plt.subplots(1, 2, figsize=(style.COLUMN_WIDTH, 1.6), sharey=True)
    plain = FuncFormatter(lambda value, _: f"{value:g}")
    for ax, scenario, letter in zip(axes, SCENARIOS, ("(a)", "(b)")):
        current, other, mdp, guard = load_regions(scenario)
        mdp = smoothed(mdp)
        ax.contourf(other, current, mdp, levels=[0.5, 2.0], colors=[GREY_FILL], zorder=1)
        for polygon in outlines(guard, other, current):
            ax.add_patch(
                Polygon(polygon, facecolor=GUARD_COLOR, edgecolor="none", alpha=0.5, zorder=2)
            )
        ax.contour(other, current, mdp, levels=[0.5], colors=[MDP_EDGE], linewidths=0.8, zorder=3)
        ax.axvline(1.0, color=GREY, lw=0.7, ls=(0, (3, 2)), zorder=4)
        ax.set_xlim(0, 2.0)
        ax.set_ylim(0, 1.0)
        ax.set_xticks([0, 0.5, 1, 1.5, 2])
        ax.set_yticks([0, 0.5, 1])
        ax.xaxis.set_major_formatter(plain)
        ax.yaxis.set_major_formatter(plain)
        style.box(ax, log_y=False)
        ax.set_xlabel(r"$w_j a_j/D$ (other)", labelpad=1.5)
        style.panel_letter(ax, letter, y=-0.38)
    axes[0].set_ylabel(r"$w_i a_i/D$ (current)", labelpad=2)

    text = dict(ha="center", va="center", fontsize=7, zorder=5)
    axes[0].text(0.40, 0.78, "both stay", color=GREY, **text)
    axes[0].text(
        1.04, 0.97, "deadline", rotation=90, color=GREY, **{**text, "ha": "left", "va": "top"}
    )
    axes[1].text(1.47, 0.40, "MDP policy\nleaves", linespacing=1.05, color=style.INK, **text)
    axes[1].text(0.705, 0.40, "guard leaves", rotation=90, color=style.INK, **text)
    fig.subplots_adjust(left=0.13, right=0.99, bottom=0.31, top=0.98, wspace=0.07)
    style.save(fig, FIGURES, "fig_shape")
