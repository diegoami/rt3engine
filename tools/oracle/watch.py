#!/usr/bin/env python3
"""Watches the running original from outside: the clock, the random state and a
company's and a chairman's money, sampled as fast as they can be read (#439).

It only reads, through /proc/<pid>/mem, and the game runs on while it does. So a
sample can fall inside a step of the game, which is what shows the order within
one; a change that comes and goes between two samples is not seen, and two
changes in one sample have no order. `watch` gives for each change how long the
gap before it was.

The driver calls it (`watch <tag> <date>` in a stage file); the reckoning on a
recorded watch, `draws_between` and `steps`, needs no game.
"""
import struct
import time

COMPANY_BYTES, PLAYER_BYTES = 30340, 3243
# Places in the records (docs/evidence/company-finance-v1.md); ledger lines of the running year.
LEDGER = lambda line: 0xd7f + line * 88
COMPANY = {name: LEDGER(line) for line, name in (
    (1, "express_revenue"), (2, "freight_revenue"), (5, "track_maintenance"), (6, "station_maintenance"),
    (7, "train_maintenance"), (8, "fuel"), (9, "interest"), (10, "overhead"), (11, "salaries"), (13, "cash"))}
PLAYER = {"player_cash": 0x154}
# How many draws are looked for between two states before it is called a new seed.
MOST_DRAWS = 200_000


def draw(state):
    """The generator's next state (0x00518be0): 32 bits, its own high half added as a signed word."""
    high = state >> 16
    return (state * 0x41c64e6d + 0x3039 + (high - 0x10000 if high & 0x8000 else high)) & 0xffffffff


def drawn(state, low, high):
    """What a draw from `low` to `high`, both included, gives from the state it leaves."""
    return low + (state & 0x7fffffff) % (high - low + 1)


def draws_between(before, after, most=MOST_DRAWS):
    """How many draws lead from one state to the other; None where none within `most` do."""
    count = 0
    while before != after:
        if count == most:
            return None
        before = draw(before)
        count += 1
    return count


def day_seed(state, minutes, day):
    """The state after the reseeding at a day's end (0x0040aaae)."""
    return (state + minutes + day * 0x25) & 0xffffffff


# The freight grid (docs/evidence/freight-movement-v1.md, *The grid*): bytes a cell, of these its prices.
CELL_BYTES, PRICE_BYTES = 0x1d7, 0x6a
TURN_SEED = 0x61


def turns(seed=TURN_SEED):
    """The table of 256 draws from 0 to 13 that says on which days a cell acts (0x00450030)."""
    table = []
    for _ in range(256):
        seed = draw(seed)
        table.append(drawn(seed, 0, 13))
    return table


def due(quarter, cells, table):
    """The cells whose turn it is in a quarter of a day, counted from the calendar's
    beginning: every fourth, from the quarter's own number of the day, 1 to 4, and of
    those the ones whose draw is the day of the month, 1 to 28, modulo 14."""
    day, part = quarter // 4 % 28 + 1, quarter % 4 + 1
    return {cell for cell in range(part & 3, cells, 4) if table[cell & 255] == day % 14}


def changed_cells(before, after):
    """The cells whose stored prices differ between two copies of the grid."""
    return {at // CELL_BYTES for at in range(0, len(after), CELL_BYTES)
            if before[at:at + PRICE_BYTES] != after[at:at + PRICE_BYTES]}


def watch_cells(memory, clock, grid, cells, until, limit, sleep=time.sleep, tick=time.perf_counter):
    """Copies the grid once in each quarter of a day, away from its ends, and
    says which cells changed since the quarter before: `[quarter, cells]`, the
    quarter being the one that ended between the two copies. None at the limit;
    a quarter that was missed leaves a gap and is not guessed."""
    def minute():
        memory.seek(clock)
        return struct.unpack("<I", memory.read(4))[0]
    start, held, out = tick(), None, []
    while True:
        now = minute()
        quarter = now // 360
        if 40 < now % 360 < 240 and (held is None or quarter != held[0]):
            memory.seek(grid)
            copy = memory.read(cells * CELL_BYTES)
            if minute() // 360 == quarter:
                if held is not None and quarter == held[0] + 1:
                    out.append([held[0], sorted(changed_cells(held[1], copy))])
                held = quarter, copy
        if now >= until:
            return out
        if tick() - start >= limit:
            return None
        sleep(0.005)


def regions(pid):
    """The writable private regions of a process."""
    with open(f"/proc/{pid}/maps", encoding="utf-8") as f:
        for line in f:
            span, mode = line.split()[:2]
            if mode.startswith("rw"):
                low, high = (int(end, 16) for end in span.split("-"))
                if high <= 1 << 32:
                    yield low, high


def find_records(memory, spans, company, player):
    """Where the records of a company and of a chairman lie, known by their
    first bytes and what they hold: `company` is (id, name), `player` the same.
    A copy that a loaded file left behind is told by `alive`, which asks the
    caller's own values. Returns every candidate."""
    found = {"company": [], "player": []}
    for low, high in spans:
        try:
            memory.seek(low)
            data = memory.read(high - low)
        except (OSError, ValueError):
            continue
        for kind, (number, name), offset, size in (("company", company, 4, COMPANY_BYTES), ("player", player, 8, PLAYER_BYTES)):
            wanted, at = name.encode("latin-1") + b"\0", 0
            while (at := data.find(wanted, at)) >= 0:
                begin = at - offset
                at += 1
                if begin >= 0 and begin + size <= len(data) and struct.unpack_from("<I", data, begin)[0] == number:
                    found[kind].append(low + begin)
    return found


def watch(memory, clock, random, places, until, limit, after=0, tick=time.perf_counter):
    """Samples until the minute counter reaches `until`; each change of anything
    is one entry `[gap in microseconds, values]`. `places` are (name, address)
    of doubles. None when the time limit comes first. With `after` it goes on for so
    many seconds once the minute is reached: for a game that stops there by itself."""
    names = ["minutes", "random", *(name for name, _ in places)]
    start = before = tick()
    entries, last, reached = [], None, None
    while True:
        # The random state is read last: a change seen in the money with the old
        # state came before the next draw.
        memory.seek(clock)
        values = [struct.unpack("<I", memory.read(4))[0]]
        rest = []
        for _, address in places:
            memory.seek(address)
            rest.append(struct.unpack("<d", memory.read(8))[0])
        memory.seek(random)
        values += [struct.unpack("<I", memory.read(4))[0], *rest]
        now = tick()
        if values != last:
            entries.append([round((now - before) * 1e6), *values])
            last = values
        before = now
        if reached is None and values[0] >= until:
            reached = now
        if reached is not None and now - reached >= after:
            return {"names": names, "entries": entries, "seconds": round(now - start, 3)}
        if reached is None and now - start >= limit:
            return None


def steps(watched, most=MOST_DRAWS):
    """What changed, in order: runs of the clock are one step; each other change
    is its own, a change of the random state with its number of draws."""
    names, out, last = watched["names"], [], None
    for _, *values in watched["entries"]:
        if last is not None:
            changed = {name: (old, new) for name, old, new in zip(names, last, values) if old != new}
            step = {name: pair for name, pair in changed.items() if name != "minutes"}
            if step:
                entry = {"minutes": [last[0], values[0]], "changed": sorted(name for name in step if name != "random")}
                if "random" in step:
                    entry["draws"] = draws_between(*step["random"], most)
                out.append(entry)
        last = values
    return out
