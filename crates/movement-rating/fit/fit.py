# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.4.6", "scipy==1.17.0"]
# ///
"""Fits the weights of `src/lib.rs` to the levels of packs, and tests them on other packs.

From `tools/body-rating.py` of itg-3d-dancing-bot by ambisinister (MIT, see LICENSE).

    cargo run --release --package grooverr-deadsync --example measure -- <packs>/{"ITL Online","Stamina RPG"}* > measured.tsv
    uv run --script crates/movement-rating/fit/fit.py measured.tsv
"""

import re
import sys

import numpy as np
from scipy.optimize import least_squares
from scipy.signal import lfilter

# The levels of these packs make the weights.
FITTED = re.compile(r"ITL Online (2023|2024)|Stamina RPG [678]")
LOWEST_FITTED_LEVEL = 5
# These packs and levels only test them.
TESTS = {
    "ITL Online 2022 and 2025": (re.compile(r"ITL Online (2022|2025)"), 7, 15),
    "Stamina RPG 4, 5 and 9": (re.compile(r"Stamina RPG [459]"), 9, 20),
}

BUSIEST_SECONDS = 4
FADES = (60, 600)
# A busy second of each measure, so that the fit sees numbers of a similar size.
SCALE = np.array([10.5753, 0.906500, 0.479165, 0.306966])
MEASURES = len(SCALE)


def read(path):
    charts = []
    with open(path) as file:
        for line in file:
            pack, _, level, rating, seconds = line.rstrip("\n").split("\t")
            seconds = np.array(seconds.split(), float).reshape(-1, MEASURES)
            charts.append((pack, int(level), float(rating), seconds))
    return charts


def prepare(seconds):
    total = np.vstack([np.zeros(MEASURES), np.cumsum(seconds, 0)])
    tired = [lfilter([1 / fade], [1, -np.exp(-1 / fade)], seconds, axis=0) for fade in FADES]
    return total, tired


def hardest(prepared, weights):
    """The measures of the hardest part and of the most tired moments of each chart."""
    parts = []
    for total, tired in prepared:
        effort = total @ weights
        length = min(BUSIEST_SECONDS, len(effort) - 1)
        start = np.argmax(effort[length:] - effort[:-length])
        busiest = (total[start + length] - total[start]) / length
        parts.append([busiest] + [each[np.argmax(each @ weights)] for each in tired])
    return np.array(parts)


def curve(values, parts):
    """`values`: the weights, an exponent for each part, the offset, the bend, and where it starts."""
    offset, bend, start = values[-3:]
    level = np.log(np.maximum(parts @ values[:MEASURES], 1e-9)) @ values[MEASURES:-3]
    return offset + level + bend * np.maximum(0, level - start) ** 2


def fit(prepared, levels):
    count = 1 + len(FADES)
    values = np.r_[np.full(MEASURES, 0.3), np.full(count, 3.6 / count), 2, 0.05, 5]
    # No weight or exponent is negative: more movement is never easier.
    low = np.r_[np.zeros(MEASURES + count), -60, 0, -8]
    high = np.r_[np.full(MEASURES, 50), np.full(count, 15), 60, 3, 40]
    for _ in range(4):  # The hardest parts depend on the weights.
        parts = hardest(prepared, values[:MEASURES])

        def miss(values):
            return np.r_[curve(values, parts) - levels, 0.03 * values[:MEASURES]]

        values = np.clip(values, low + 1e-7, high - 1e-7)
        values = least_squares(miss, values, bounds=(low, high), loss="soft_l1", f_scale=0.7, max_nfev=200).x
    return values


def constants(values):
    """The same model without the scale, with 1 as the first weight, and 12.5 for a typical 12."""
    weights = values[:MEASURES] / SCALE
    exponents = values[MEASURES:-3]
    size = weights[0]
    shift = exponents.sum() * np.log(size)
    return np.r_[weights / size, exponents, values[-3] + shift + 0.5, values[-2], values[-1] - shift]


def report(name, ratings, levels):
    off = np.floor(ratings) - levels
    exact, near = 100 * np.mean(off == 0), 100 * np.mean(np.abs(off) <= 1)
    lean = np.median(ratings - levels - 0.5)
    print(f"  {name}: {len(levels)} charts, {exact:.1f}% exact, {near:.1f}% within one, {lean:+.2f} in the median")


def main():
    charts = read(sys.argv[1])
    fitted = [chart for chart in charts if FITTED.match(chart[0]) and chart[1] >= LOWEST_FITTED_LEVEL]
    prepared = [prepare(seconds / SCALE) for *_, seconds in fitted]
    found = constants(fit(prepared, np.array([level for _, level, *_ in fitted], float)))

    print(f"Fitted to {len(fitted)} charts:")
    print("  WEIGHTS", np.round(found[:MEASURES], 5).tolist())
    print("  BUSIEST_EXPONENT, FADE_EXPONENTS", np.round(found[MEASURES:-3], 5).tolist())
    print("  OFFSET, BEND, BEND_START", np.round(found[-3:], 5).tolist())
    for title, rate in [("With these", lambda chart: None), ("With those of src/lib.rs", lambda chart: chart[2])]:
        print(title + ":")
        for name, (packs, lowest, highest) in TESTS.items():
            test = [chart for chart in charts if packs.match(chart[0]) and lowest <= chart[1] <= highest]
            levels = np.array([chart[1] for chart in test])
            ratings = [rate(chart) for chart in test]
            if ratings[0] is None:
                ratings = curve(found, hardest([prepare(chart[3]) for chart in test], found[:MEASURES]))
            report(name, np.array(ratings), levels)


main()
