#!/usr/bin/env python3
"""Tests of tools/journey_proof.py: python3 tools/journey-proof-test.py"""

import copy
import unittest

from journey_proof import (GO_WEST, OPENING_YEARS, interrupted_before_the_purchase,
                           not_all_of, not_the_opening_years, not_the_whole_journey,
                           ordered, shown, unequal_pixels)


def game(tick, orders):
    return {"tick": tick, "orders": orders, "digest": f"{tick * 100 + orders:064x}"}


def process(part, opened, closed, outcome):
    return {"part": part, "opened": opened, "closed": closed, "outcome": outcome,
            "replayed": closed["digest"], "replayed_outcome": outcome}


def whole():
    gold = "gold in January 1840"
    return [
        process("build", game(0, 0), game(0, 3), "pending"),
        process("buy", game(0, 3), game(94, 5), gold),
        process("return", game(94, 5), game(94, 5), gold),
    ]


class Journey(unittest.TestCase):
    def refused(self, words, change):
        processes = copy.deepcopy(whole())
        changed = change(processes)
        why = not_the_whole_journey(processes if changed is None else changed)
        self.assertIsNotNone(why)
        self.assertIn(words, why)

    def test_the_whole_journey_passes(self):
        self.assertIsNone(not_the_whole_journey(whole()))
        self.assertIsNone(interrupted_before_the_purchase(whole()))

    def test_a_journey_cut_short_does_not(self):
        # The one of #405: two processes, and no medal in either.
        def cut(processes):
            for one in processes:
                one["outcome"] = one["replayed_outcome"] = "pending"
            return processes[:2]
        self.refused("2 process(es)", cut)
        self.refused("2 process(es)", lambda all: all[:2])
        self.refused("1 process(es)", lambda all: all[:1])
        self.refused("0 process(es)", lambda all: [])

    def test_a_journey_without_a_medal_does_not(self):
        for outcome in ("pending", "lost in January 1866", "?", "golden"):
            def without(processes):
                for one in processes[1:]:
                    one["outcome"] = one["replayed_outcome"] = outcome
            self.refused("no medal", without)

    def test_the_medal_must_come_back(self):
        def forgotten(processes):
            processes[2]["outcome"] = processes[2]["replayed_outcome"] = "pending"
        self.refused("the last start shows pending", forgotten)

        def says_so_only(processes):
            processes[1]["replayed_outcome"] = "pending"
        self.refused("rt3ctl pending", says_so_only)

    def test_the_same_game_must_come_back(self):
        self.refused("did not open", lambda all: all[2].update(opened=game(93, 5)))
        self.refused("changed the game", lambda all: all[2].update(
            closed=game(95, 5), replayed=game(95, 5)["digest"]))
        self.refused("another state", lambda all: all[0].update(replayed="0" * 64))

    def test_an_interruption_after_the_purchase_does_not(self):
        self.refused("no process was closed with three orders", lambda all: [
            all[1] | {"opened": game(0, 0)}, all[2], all[2]])


def years():
    """A whole record of the opening years, as the real program made one."""
    def one(part, opened, closed, date, orders, states):
        return process(part, opened, closed, "pending") | {
            "game": "eastern-canada-001", "date": date, "shown": states,
            "ordered": [{"kind": kind, "tick": tick} for kind, tick in orders]}
    return [
        one("build", game(0, 0), game(0, 4), "January 1893",
            [("issue-bond", 0), ("build-trackside-station", 0),
             ("build-trackside-station", 0), ("build-track-path", 0)],
            [["briefing"], [], ["company money"], ["bonds"],
             ["bonds", "question of money"], [], ["news: newspaper"], [], ["file menu"]]),
        one("play", game(0, 4), game(720, 11), "January 1895",
            [("buy-train", 0), ("choose-cargo", 0), ("assign-schedule", 0),
             ("build-service", 0), ("build-service", 0), ("build-service", 0),
             ("buy-industry", 371)],
            [[], ["train window"], ["cargo choice", "train window"], [],
             ["company money"], ["ledger"], [], ["industry"], ["question of industry"],
             [], ["news: question"], ["file menu", "news: question"]]),
        one("answer", game(720, 11), game(1842, 12), "February 1898",
            [("answer-choice", 720)],
            [["news: question"], [], ["news: newspaper"], [], ["file menu"]]),
        one("return", game(1842, 12), game(1842, 12), "February 1898", [],
            [[], ["company money"], [], ["file menu"]]),
    ]


class Years(unittest.TestCase):
    def refused(self, words, change):
        processes = years()
        changed = change(processes)
        why = not_the_opening_years(processes if changed is None else changed)
        self.assertIsNotNone(why)
        self.assertIn(words, why)

    def test_the_whole_of_them_passes(self):
        self.assertIsNone(not_the_opening_years(years()))
        self.assertIsNone(not_all_of(OPENING_YEARS, years()))

    def test_each_kind_has_its_own_list(self):
        self.assertIsNone(not_all_of(GO_WEST, whole()))
        self.assertIsNotNone(not_all_of(GO_WEST, years()))
        self.assertIsNotNone(not_all_of(OPENING_YEARS, whole()))
        for kind in ("", None, "sandbox"):
            for processes in (whole(), years()):
                self.assertIn("no list", not_all_of(kind, processes))

    def test_a_run_cut_short_does_not(self):
        for count in range(4):
            self.refused(f"{count} process(es)", lambda all: all[:count])
        # The same number of processes, and one of them left out.
        self.refused("did not open", lambda all: [all[0], all[1], all[3], all[3]])
        self.refused("stands where answer belongs", lambda all: [
            all[0], all[1], all[1] | {"opened": all[1]["closed"]},
            all[3] | {"opened": all[1]["closed"]}])

    def test_every_order_belongs_and_in_its_place(self):
        for index, count in ((0, 4), (1, 4), (2, 1)):
            for left_out in range(count):
                self.refused("ordered", lambda all: all[index]["ordered"].pop(left_out)
                             and None)
        self.refused("ordered", lambda all: all[1]["ordered"].reverse())
        self.refused("ordered", lambda all: all[3]["ordered"].append(
            {"kind": "issue-bond", "tick": 1842}))
        self.refused("closed with 5 orders", lambda all: [
            all[0] | {"closed": game(0, 5), "replayed": game(0, 5)["digest"]},
            all[1] | {"opened": game(0, 5)}, *all[2:]])

    def test_everything_that_belongs_must_have_been_seen(self):
        for index, words in (
                (0, "briefing"), (0, "bonds"), (0, "question of money"),
                (0, "news: newspaper"), (1, "train window"), (1, "cargo choice"),
                (1, "company money"), (1, "ledger"), (1, "industry"),
                (1, "question of industry"), (1, "news: question"),
                (2, "news: question"), (2, "news: newspaper"), (3, "company money")):
            def unseen(all):
                all[index]["shown"] = [[one for one in state if one != words]
                                       for state in all[index]["shown"]]
            self.refused(f"never seen: {words}", unseen)
        self.refused("never seen", lambda all: all[3].update(shown=[]))

    def test_a_year_is_run_and_the_question_waits(self):
        self.refused("within the year", lambda all: all[1]["ordered"][6].update(tick=359))
        self.refused("before the train was sent", lambda all: all[1]["ordered"][2].update(
            tick=1))
        self.refused("not as January 1895", lambda all: all[1].update(date="May 1894"))
        self.refused("not closed at the question", lambda all: all[1]["shown"].append([]))
        self.refused("not closed at the question",
                     lambda all: all[1]["shown"].extend([[], ["file menu"]]))
        waits = years()
        waits[1]["shown"][-1] = ["file menu"]
        self.assertIsNone(not_the_opening_years(waits))
        self.refused("did not come back", lambda all: all[2]["shown"].insert(0, []))
        self.refused("asked again", lambda all: all[3]["shown"].append(["news: question"]))
        self.refused("when it did not run",
                     lambda all: all[0]["ordered"][1].update(tick=1))
        self.refused("before the question was answered",
                     lambda all: all[2]["ordered"][0].update(tick=721))
        self.refused("before the papers", lambda all: all[2].update(date="January 1898"))
        self.refused("before the papers", lambda all: all[2].update(date=None))

    def test_the_same_game_must_come_back(self):
        self.refused("did not open", lambda all: all[1].update(opened=game(1, 4)))
        self.refused("another state", lambda all: all[2].update(replayed="0" * 64))
        self.refused("another scenario", lambda all: all[2].update(game="go-west-001"))
        self.refused("rt3ctl gold", lambda all: all[1].update(
            replayed_outcome="gold in January 1895"))
        self.refused("changed the game", lambda all: all[3].update(
            closed=game(1843, 12), replayed=game(1843, 12)["digest"]))

    def test_what_the_program_says_is_read_without_the_days_number(self):
        self.assertEqual(shown("shows: nothing\n"), [])
        self.assertEqual(shown("shows: file menu, news 12: question"),
                         ["file menu", "news: question"])
        self.assertEqual(shown("shows: news 2 again: newspaper"), ["news: newspaper"])
        self.assertIsNone(shown("opened tick 0 orders 0"))

    def test_the_orders_of_a_log_are_named(self):
        log = [{"format": "a header"},
               {"at_tick": 0, "order": {"issue-bond": {}}},
               {"at_tick": 7, "order": "remove-last-build"}]
        self.assertEqual(ordered(log), [{"kind": "issue-bond", "tick": 0},
                                        {"kind": "remove-last-build", "tick": 7}])


class Pictures(unittest.TestCase):
    def test_one_step_in_any_channel_is_a_difference(self):
        black = bytes(12)
        self.assertEqual(unequal_pixels(black, black), 0)
        for channel in range(12):
            for value in (1, 128, 255):
                other = bytearray(black)
                other[channel] = value
                self.assertEqual(unequal_pixels(black, bytes(other)), 1)

    def test_a_pixel_counts_once(self):
        self.assertEqual(unequal_pixels(bytes(12), bytes([1] * 6 + [0] * 6)), 2)
        self.assertEqual(unequal_pixels(bytes(12), bytes([255] * 12)), 4)

    def test_two_sizes_are_no_comparison(self):
        with self.assertRaises(ValueError):
            unequal_pixels(bytes(3), bytes(6))


if __name__ == "__main__":
    unittest.main()
