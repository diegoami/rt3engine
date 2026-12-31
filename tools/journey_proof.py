"""What a record of a rehearsed journey must show, and how pictures are compared
(tools/x11-journey.py). No dependency, so that it is tested everywhere:
tools/journey-proof-test.py.

A plan names its kind, and a record is held to all of that kind's list, whatever the
plan asks for: `go-west`, interrupted before the purchase and won, and
`opening-years`, *Eastern Canada* with costs past the question of January 1895 and the
papers of January 1898.
"""

import re

GO_WEST, OPENING_YEARS = "go-west", "opening-years"
MONTHS = ("January February March April May June July August September "
          "October November December").split()
MEDALS = ("gold", "silver", "bronze")


def unequal_pixels(one, other):
    """How many pixels of two equally long RGB byte strings differ, by any
    amount in any channel."""
    if len(one) != len(other) or len(one) % 3:
        raise ValueError("not two RGB pictures of one size")
    if one == other:
        return 0
    size = len(one)
    delta = (int.from_bytes(one, "big") ^ int.from_bytes(other, "big")).to_bytes(
        size, "big")
    return sum(1 for r, g, b in zip(delta[::3], delta[1::3], delta[2::3])
               if r or g or b)


def interrupted_before_the_purchase(processes):
    """Why the record shows no interruption before the purchase, or None."""
    for one, other in zip(processes, processes[1:]):
        if one["closed"]["orders"] == 3 and other["closed"]["orders"] > 4:
            if one["outcome"] != "pending":
                return f"the outcome was {one['outcome']} already"
            if one["closed"] != other["opened"]:
                return "the game was not opened with what it was closed with"
            return None
    return "no process was closed with three orders and followed by the purchase"


def not_the_whole_journey(processes):
    """Why the record is not the whole journey, or None: three processes, a medal
    before the last is opened, and the last holds that very game. What the plan
    asks for is not looked at. `outcome` is the window's word, `replayed_outcome`
    that of rt3ctl over the closed game."""
    if len(processes) < 3:
        return f"{len(processes)} process(es), not three"
    why = interrupted_before_the_purchase(processes)
    if why:
        return why
    for one, other in zip(processes, processes[1:]):
        if one["closed"] != other["opened"]:
            return f"{other['part']} did not open what {one['part']} closed"
    for one in processes:
        if one["replayed"] != one["closed"]["digest"]:
            return f"{one['part']}: rt3ctl replays another state"
        if one["outcome"] != one["replayed_outcome"]:
            return (f"{one['part']}: the window says {one['outcome']}, "
                    f"rt3ctl {one['replayed_outcome']}")
    won, last = processes[-2], processes[-1]
    if won["outcome"].split(" in ")[0] not in MEDALS:
        return f"no medal before the last start: {won['outcome']}"
    if last["outcome"] != won["outcome"]:
        return f"the last start shows {last['outcome']}, not {won['outcome']}"
    if last["closed"] != last["opened"]:
        return "the last process changed the game it was to show"
    return None


def months(date):
    """The months of `January 1895` since the year 0, or 0."""
    found = re.fullmatch(rf"({'|'.join(MONTHS)}) (\d+)", date or "")
    return int(found[2]) * 12 + MONTHS.index(found[1]) + 1 if found else 0


def shown(line):
    """What a line of the program says is open over the world, without the number of a
    piece of news, which is the day's: `news 2: question` is `news: question`. None for
    another line."""
    if not line.startswith("shows: "):
        return None
    words = line.strip().removeprefix("shows: ")
    words = re.sub(r"\bnews \d+(?: again)?: ", "news: ", words)
    return [] if words == "nothing" else words.split(", ")


def ordered(lines):
    """The kind and the tick of every order in the lines of a session's log."""
    given = []
    for entry in lines:
        order = entry.get("order")
        if order is None:
            continue
        kind = order if isinstance(order, str) else next(iter(order))
        given.append({"kind": kind, "tick": entry["at_tick"]})
    return given


# What each process of the opening years orders, one after another and nothing else,
# and what must have stood open in its window at some time.
OPENING = (
    ("build",
     ["issue-bond", "build-trackside-station", "build-trackside-station",
      "build-track-path"],
     {"briefing", "company money", "bonds", "question of money", "news: newspaper"}),
    ("play",
     ["buy-train", "choose-cargo", "assign-schedule", "build-service", "build-service",
      "build-service", "buy-industry"],
     {"train window", "cargo choice", "company money", "ledger", "industry",
      "question of industry", "news: question"}),
    ("answer", ["answer-choice"], {"news: question", "news: newspaper"}),
    ("return", [], {"company money"}),
)
YEAR = 12 * 30


def not_the_opening_years(processes):
    """Why the record is not all of the opening years, or None. Each process has, beside
    what a journey's has, `game`, the name of its save, `ordered`, the orders given
    in it with their ticks, and `shown`, what stood open one after another."""
    if len(processes) != len(OPENING):
        return f"{len(processes)} process(es), not {len(OPENING)}"
    for one, other in zip(processes, processes[1:]):
        if one["closed"] != other["opened"]:
            return f"{other['part']} did not open what {one['part']} closed"
    count = 0
    for one, (part, orders, seen) in zip(processes, OPENING):
        if one["part"] != part:
            return f"{one['part']} stands where {part} belongs"
        if not one["game"].startswith("eastern-canada-"):
            return f"{part}: {one['game']} is another scenario"
        if one["replayed"] != one["closed"]["digest"]:
            return f"{part}: rt3ctl replays another state"
        if (one["outcome"], one["replayed_outcome"]) != ("pending", "pending"):
            return (f"{part}: the window says {one['outcome']}, "
                    f"rt3ctl {one['replayed_outcome']}, not pending")
        given = [order["kind"] for order in one["ordered"]]
        if given != orders:
            return f"{part}: ordered {given}, not {orders}"
        if one["opened"]["orders"] != count:
            return f"{part}: opened with {one['opened']['orders']} orders, not {count}"
        count += len(orders)
        if one["closed"]["orders"] != count:
            return f"{part}: closed with {one['closed']['orders']} orders, not {count}"
        for order in one["ordered"]:
            if not one["opened"]["tick"] <= order["tick"] <= one["closed"]["tick"]:
                return f"{part}: {order['kind']} at tick {order['tick']}, when it did not run"
        missing = seen - {words for state in one["shown"] for words in state}
        if missing:
            return f"{part}: never seen: {', '.join(sorted(missing))}"
    build, play, answer, last = processes
    if build["opened"]["tick"] or build["closed"]["tick"]:
        return "build: the clock ran before the line was laid"
    *first, farm = play["ordered"]
    if any(order["tick"] for order in first):
        return "play: the clock ran before the train was sent"
    if farm["tick"] < YEAR:
        return f"play: the industry was bought at tick {farm['tick']}, within the year"
    if months(play["date"]) != months("January 1895"):
        return f"play: closed in {play['date']}, not as January 1895 asks"
    # Under the file menu, by which one quits, the question waits (#769).
    before = [state for state in play["shown"] if state != ["file menu"]]
    if not before or "news: question" not in before[-1]:
        return "play: not closed at the question"
    if "news: question" not in answer["shown"][0]:
        return "answer: the question did not come back"
    if answer["ordered"][0]["tick"] != answer["opened"]["tick"]:
        return "answer: the clock ran before the question was answered"
    # The map's own paper of January 1898, which comes while the clock runs.
    if months(answer["date"]) <= months("January 1898"):
        return f"answer: closed in {answer['date']}, before the papers of 1898"
    if any("news: question" in state for state in last["shown"]):
        return "return: it was asked again"
    if last["closed"] != last["opened"]:
        return "the last process changed the game it was to show"
    return None


def not_all_of(kind, processes):
    """Why the record is not the whole of a plan's kind, or None."""
    lists = {GO_WEST: not_the_whole_journey, OPENING_YEARS: not_the_opening_years}
    if kind not in lists:
        return f"no list for a journey of the kind {kind!r}"
    return lists[kind](processes)
