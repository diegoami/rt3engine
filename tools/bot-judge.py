#!/usr/bin/env python3
"""Judge a trial of two versions of the bot by the guard that every one of them has.

  tools/bot-judge.py TABLE.tsv [TABLE.tsv ...] [--games LIST] [--results FOLDER]

The tables are the part-N.tsv of tools/bot-versions.sh (ways old and new) or of
tools/bot-mirrored.sh (straight and mirrored), all parts together. LIST is the list of the trial:
without it a missing game is not noticed. FOLDER holds the result files (*.json, searched through
all folders in it): with them the month of the first train is told, for version 9 and later.

The guard: medals worse in no more than two pairs more than better; points (gold 3, silver 2,
bronze 1) no more than 3 % fewer; no more than one company more lost. Ends with 0 if it holds.
Judge nothing before all parts are whole.
"""
import argparse
import csv
import json
import pathlib
import sys
from math import comb

POINTS = {"gold": 3, "silver": 2, "bronze": 1}
SIDES = {"old": 0, "straight": 0, "new": 1, "mirrored": 1}


def read(tables):
    games = {}
    for table in tables:
        with open(table, encoding="utf-8") as lines:
            for row in csv.DictReader(lines, delimiter="\t"):
                games[row["map"], int(row["seed"]), SIDES[row["way"]]] = row
    return games


def by_chance(better, worse):
    """How often two that are equal are at least so far apart, by the signs alone."""
    count, less = better + worse, min(better, worse)
    if count == 0:
        return 1.0
    return min(1.0, 2 * sum(comb(count, one) for one in range(less + 1)) / 2**count)


def judge(games, pairs):
    points, lost, medals = [0, 0], [0, 0], [0, 0]
    better = worse = same = 0
    for name, seed in pairs:
        both = [games[name, seed, side] for side in (0, 1)]
        worth = [POINTS.get(one["result"], 0) for one in both]
        for side, one in enumerate(both):
            points[side] += worth[side]
            medals[side] += worth[side] > 0
            lost[side] += bool(one["company lost"])
        better += worth[1] > worth[0]
        worse += worth[1] < worth[0]
        same += both[0]["state"] == both[1]["state"]
    fewer = 100 * (1 - points[1] / points[0]) if points[0] else 0.0
    checks = [
        (f"better {better}, worse {worse}, by chance {by_chance(better, worse):.2f}", worse - better <= 2),
        (f"points {points[0]} and {points[1]}, {fewer:.1f} % fewer", fewer <= 3.0),
        (f"companies lost {lost[0]} and {lost[1]}", lost[1] - lost[0] <= 1),
    ]
    print(f"{len(pairs)} pairs, {same} end in the same digest, medals {medals[0]} and {medals[1]}")
    for words, holds in checks:
        print("holds " if holds else "MISSED", words)
    return all(holds for _, holds in checks)


def first_trains(folder, games, pairs):
    """The month of each game's first train, by the digest of its last state."""
    months = {}
    for path in pathlib.Path(folder).rglob("*.json"):
        try:
            finish = json.loads(path.read_text(encoding="utf-8")).get("finish", {})
        except (ValueError, AttributeError):
            continue
        if "first_train" in finish:
            months[finish["state_sha256"]] = finish["first_train"]
    late, early, strayed = [0, 0], 0, []
    for name, seed in pairs:
        both = [games[name, seed, side]["state"] for side in (0, 1)]
        if any(one not in months for one in both):
            sys.exit(f"no result file with the month of the first train for {name} {seed}")
        for side, one in enumerate(both):
            late[side] += months[one] is None or months[one] >= 12
        if months[both[0]] is not None and months[both[0]] < 3:
            early += 1
            if both[0] != both[1]:
                strayed.append(f"{name} {seed}")
    print(f"no train in the first twelve months: {late[0]} and {late[1]}")
    print(f"first train in the first three months: {early} games, another digest in {len(strayed)}: {strayed}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    parser.add_argument("tables", nargs="+")
    parser.add_argument("--games")
    parser.add_argument("--results")
    asked = parser.parse_args()
    games = read(asked.tables)
    pairs = sorted({(name, seed) for name, seed, _ in games})
    if asked.games:
        with open(asked.games, encoding="utf-8") as lines:
            rows = [line.strip().rsplit("|", 1) for line in lines if line.strip()]
        pairs = sorted((name, int(seed)) for name, seed in rows)
    missing = [one for one in pairs for side in (0, 1) if (*one, side) not in games]
    if missing:
        sys.exit(f"{len(missing)} games are missing, nothing is judged: {missing[:5]}")
    holds = judge(games, pairs)
    if asked.results:
        first_trains(asked.results, games, pairs)
    return 0 if holds else 1


if __name__ == "__main__":
    sys.exit(main())
