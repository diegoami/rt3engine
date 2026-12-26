#!/usr/bin/env python3
"""Compare a 9701 cargo trip in the engine with the recorded original run.

    python3 tools/cargo-trip-engine.py RUNS --home INSTALL [--out FILE | --check FILE]

RUNS holds `a`, `b`, and `control`. Their `*-built.gms` saves precede train
purchase. The recorded original trip supplies the later witness windows.
"""
import argparse
import json
import math
import os
import runpy
import subprocess
import sys
from datetime import datetime
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
ORIGINAL = runpy.run_path(str(REPO / "tools/cargo-trip.py"))
SAVE = ORIGINAL["save_state"]
TRACE = ["cargo", "run", "-q", "--release", "-p", "rt3ctl", "--example", "cargo_trip_trace", "--"]
FIELD = "freight_revenue"
CLOTHING = "Clothing"
TICK = 1344
BASE_PRICE = 16
LOAD_TOLERANCE = 0.0001
MONEY_TOLERANCE = 0.02
EASY, NORMAL = 1.37, 1.13
WEEKS = (7, 15, 22, 30, 37, 45, 52, 60)


def station(point, name):
    return next(one for one in point["stations"] if one["name"] == name)


def clothing(point, name):
    return next(one for one in station(point, name)["cargo"] if one["name"] == CLOTHING)


def minutes(date):
    date = datetime.fromisoformat(date)
    return SAVE.minutes_of(date.year, date.month, date.day) + 60 * date.hour + date.minute


def ledger_change(before, after):
    """The signed changes in the company's books, including cash and loads."""
    return {name: after["books"][name] - value for name, value in before["books"].items()}


def reconcile(before, after):
    """Explain a freight credit after subtracting the other recorded cash flows."""
    delta = ledger_change(before, after)
    other = math.fsum(amount for name, amount in delta.items() if name not in (FIELD, "cash", "loads"))
    residual = delta["cash"] - other - delta[FIELD]
    return {"freight": round(delta[FIELD], 6), "cash": round(delta["cash"], 6),
            "other": round(other, 6), "residual": round(residual, 6),
            "book_loads": round(delta["loads"], 6),
            "clothing_hauled": round(after["clothing_hauled"] - before["clothing_hauled"], 6),
            "cash_reconciles": abs(residual) <= MONEY_TOLERANCE}


def deliver(points):
    pairs = zip(points, points[1:])
    return next(((a, b) for a, b in pairs if b["books"][FIELD] > a["books"][FIELD]), None)


def near_window(minute, window):
    """One engine tick of resolution on either edge of a saved observation window."""
    return minute is not None and window[0] - TICK <= minute <= window[1] + TICK


def startup(original, engine):
    result = {}
    for saved in original["stations"]:
        here = station(engine, saved["name"])
        same_prices = all(abs(car["price"] - saved["price"][i]) <= BASE_PRICE
                          for i, car in enumerate(here["cargo"], 1))
        same_stock = all(abs(car["stock"] - saved["stock"][i]) <= LOAD_TOLERANCE
                         for i, car in enumerate(here["cargo"], 1))
        same_cell = here["cell"] == list(map(math.floor, saved["cell"]))
        stock = clothing(engine, saved["name"])
        same_clothing_cells = all(abs(before - after) <= LOAD_TOLERANCE
                                  for before, after in zip(saved["clothing_cells"], stock["cells"], strict=True))
        result[saved["name"]] = {"cell": here["cell"], "size": here["size"],
                                 "cells": stock["cells"], "price": stock["price"], "stock": stock["stock"],
                                 "home": stock["home"], "same_prices": same_prices,
                                 "same_stock": same_stock, "same_cell": same_cell,
                                 "same_clothing_cells": same_clothing_cells}
    return result


def expenses(trace, original):
    weeks = []
    points = trace["points"]
    for tick in WEEKS:
        delta = ledger_change(points[tick - 1], points[tick])
        changes = {line: round(value, 6) for line, value in delta.items() if abs(value) >= 0.000001}
        weeks.append({"date": SAVE.date_of(points[tick]["minute"]), "tick": tick, "delta": changes})
    month_ends = [one["delta"] for one in weeks if one["tick"] % 30 == 0]
    original_ends = [one["changed"] for one in original["months"]]
    monthly_costs_match = all(abs(engine.get(line, 0) - saved.get(line, 0)) <= MONEY_TOLERANCE
                              for engine, saved in zip(month_ends, original_ends, strict=True)
                              for line in ("train_maintenance", "fuel"))
    # The original's weeks are told by the save that shows them first: a tick or less apart.
    upkeep = original.get("upkeep")
    weekly = upkeep and len(upkeep) == len(weeks) and all(
        abs(one["delta"].get("train_maintenance", 0) - saved[1]) <= MONEY_TOLERANCE
        for one, saved in zip(weeks, upkeep))
    return {"weekly_maintenance_matches": bool(weekly), "engine_weeks": weeks, "original_weeks": original.get("upkeep"),
            "original_months": original["months"], "monthly_train_costs_match": monthly_costs_match}


def series(points):
    rows = []
    for point in points:
        bath = clothing(point, "Bath")
        gloucester = clothing(point, "Gloucester")
        train = point["train"] or {}
        car = next((one for one in train.get("cars", []) if one["cargo"] == CLOTHING), None)
        rows.append([point["tick"], point["minute"], round(bath["stock"], 6),
                     round(gloucester["home"], 6), round(gloucester["stock"], 6),
                     bath["price"], gloucester["price"], car and round(car["loads"], 6),
                     train.get("dwelling"), train.get("worth_in_motion"),
                     round(point["books"]["cash"], 6), round(point["books"][FIELD], 6), point["clothing_hauled"]])
    return rows


def compare(trace, original, original_start):
    initial = startup(original_start, trace["before"])
    matches_start = (trace["before"]["minute"] == original_start["minutes"]
                     and abs(trace["before"]["books"]["cash"] - original_start["books"]["cash"]) <= MONEY_TOLERANCE
                     and all(one["same_cell"] and one["same_prices"] and one["same_stock"]
                             and one["same_clothing_cells"]
                             for one in initial.values()))
    out = {"save_sha256": trace["save_sha256"], "seed": trace["seed"],
           "initial_digest": trace["initial_digest"], "end_digest": trace["end_digest"],
           "start": initial, "matches_start": matches_start, "expenses": expenses(trace, original),
           "rows": series(trace["points"])}
    if trace["points"][0]["train"] is None:
        out["no_delivery"] = all(point["train"] is None and not point["books"][FIELD]
                                 and not point["clothing_hauled"] for point in trace["points"])
        return out
    points = trace["points"]
    bought = points[0]
    cargo = bought["train"]["cars"]
    if len(cargo) != 1 or cargo[0]["cargo"] != CLOTHING:
        raise ValueError(f"the engine loaded {cargo}, expected one cargo for the trip")
    value = cargo[0]["worth"]
    factor = NORMAL / EASY
    taken = clothing(trace["before"], "Bath")["stock"] - clothing(bought, "Bath")["stock"]
    out["purchase"] = {"cargo": cargo[0]["cargo"], "loads": cargo[0]["loads"], "taken": taken,
                       "engine_value": value, "original_value": original["rules"]["value"]["has"],
                       "at_original_difficulty": round(value * factor, 6),
                       "original_cost_basis": original["rules"]["value"]["cost"]}
    found = deliver(points)
    if found is None:
        raise ValueError("the engine did not deliver within the trace")
    before, after = found
    calls = after["train"]["calls"]
    left = next(one["departure"] for one in calls if one["station"] == "Bath")
    away = next((call["departure"] for point in points[after["tick"]:]
                 for call in point["train"]["calls"] if call["station"] == "Gloucester"
                 and call["departure"] is not None), None)
    original_rows = original["rows"]
    first_paid = next(i for i, one in enumerate(original_rows) if one[-1] > 0)
    original_arrival = [minutes(one[0]) for one in original_rows[first_paid - 1:first_paid + 1]]
    loading = original["rules"]["loading"]["between"]
    unloading = original["rules"]["unloading"]["between"]
    stand = (away - after["tick"]) * TICK if away is not None else None
    out["timing"] = {"left": bought["minute"] + left * TICK,
                     "due_to_leave": original["rules"]["loading"]["due"],
                     "original_loading_window": loading, "loading_holds": near_window(left * TICK, loading),
                     "delivery": after["minute"], "original_arrival_window": original_arrival,
                     "arrival_holds": near_window(after["minute"], original_arrival),
                     "away": bought["minute"] + away * TICK if away is not None else None,
                     "unloading": stand, "original_unloading_window": unloading,
                     "unloading_holds": near_window(stand, unloading)}
    receipt = reconcile(before, after)
    out["delivery"] = {**receipt, "original_freight": original["rules"]["pay"]["got"],
                       "at_original_difficulty": round(receipt["freight"] * factor, 6),
                       "engine_kept": round(receipt["freight"] / value, 9),
                       "original_kept": round(original["rules"]["pay"]["got"] / out["purchase"]["original_value"], 9),
                       "home_delta": round(clothing(after, "Gloucester")["home"]
                                           - clothing(before, "Gloucester")["home"], 6)}
    return out


def read(runs, home, reference):
    paths = [runs / lane / f"{lane}-built.gms" for lane in ("a", "b", "control")]
    told = subprocess.run([*ORIGINAL["READER"], *map(str, paths)], cwd=REPO, check=True,
                          capture_output=True, text=True).stdout.splitlines()
    result = {}
    for lane, path, vehicle in zip(("a", "b", "control"), paths, told, strict=True):
        control = lane == "control"
        args = [*TRACE, str(home), str(path), "control" if control else "trip"]
        data = subprocess.run(args, cwd=REPO, check=True, capture_output=True, text=True)
        original = reference["control"] if control else reference["runs"][lane]
        state = SAVE.read(path)
        across = 80
        original_start = ORIGINAL["held"](state, json.loads(vehicle), across)
        for stop in original_start["stations"]:
            _, nearby = ORIGINAL["cells"](state, stop["cell"])
            stop["clothing_cells"] = [state["grid"]["stock"][(z * across + x) * SAVE.CARGOES + 8]
                                      for x, z in nearby]
        result[lane] = compare(json.loads(data.stdout), original, original_start)
    paired = [result[lane] for lane in ("a", "b")]
    loading_holds = all(one["matches_start"] and abs(one["purchase"]["loads"] - 1) <= LOAD_TOLERANCE
                        and abs(one["purchase"]["taken"] - 1) <= LOAD_TOLERANCE for one in paired)
    delivery_holds = all(abs(one["delivery"]["freight"] - one["delivery"]["original_freight"]) <= MONEY_TOLERANCE
                         for one in paired)
    timing_holds = {name: all(one["timing"][name] for one in paired)
                    for name in ("loading_holds", "arrival_holds", "unloading_holds")}
    weeks_hold = all(one["expenses"]["weekly_maintenance_matches"] for one in paired)
    counted = all(abs(one["delivery"]["book_loads"] - one["purchase"]["loads"]) <= LOAD_TOLERANCE for one in paired)
    says = lambda held: "pass" if held else "mismatch"
    expenses_hold = all(one["expenses"]["monthly_train_costs_match"] for one in paired)
    rows = {"station-loading": "pass" if loading_holds else "mismatch",
            "delivery-pay": "pass" if delivery_holds else "mismatch",
            "train-costs": says(expenses_hold),
            "first-loading": says(timing_holds["loading_holds"]),
            "arrival": says(timing_holds["arrival_holds"]),
            "unloading": says(timing_holds["unloading_holds"]),
            "train-maintenance": says(weeks_hold), "loads-in-the-books": says(counted)}
    return {"schema": "engine-cargo-trip/v1", "runs": result, "rows": rows,
            "columns": ["tick", "game_minute", "bath_near_loads", "gloucester_cell_loads",
                        "gloucester_near_loads", "bath_price", "gloucester_price", "onboard_loads",
                        "dwelling", "worth_in_motion", "cash", "freight_revenue", "clothing_hauled"]}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("runs", type=Path)
    parser.add_argument("--home", type=Path, default=os.environ.get("RT3_HOME"))
    target = parser.add_mutually_exclusive_group()
    target.add_argument("--out", type=Path)
    target.add_argument("--check", type=Path)
    args = parser.parse_args(argv)
    try:
        if args.home is None:
            raise ValueError("use --home or set RT3_HOME")
        reference = json.loads((REPO / "docs/evidence/cargo-trip-105-v1.json").read_text())
        report = read(args.runs.resolve(), args.home.resolve(), reference)
    except (OSError, ValueError, StopIteration, KeyError, subprocess.CalledProcessError, SAVE.Unreadable) as error:
        print(f"cargo-trip-engine: {getattr(error, 'stderr', None) or error}", file=sys.stderr)
        return 2
    output = ORIGINAL["format_report"](report)
    if args.check:
        if args.check.read_text() != output:
            print("cargo-trip-engine: the artifact differs from the paired runs", file=sys.stderr)
            return 1
    elif args.out:
        args.out.write_text(output)
    else:
        print(output, end="")
    for name, result in report["rows"].items():
        print(f"cargo-trip-engine: {name} {result}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
