"""What a record of the interrupted Go West! journey must show, and how pictures
are compared (tools/x11-journey.py). No dependency, so that it is tested
everywhere: tools/journey-proof-test.py.
"""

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
