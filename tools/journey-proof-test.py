#!/usr/bin/env python3
"""Tests of tools/journey_proof.py: python3 tools/journey-proof-test.py"""

import copy
import unittest

from journey_proof import (interrupted_before_the_purchase, not_the_whole_journey,
                           unequal_pixels)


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
