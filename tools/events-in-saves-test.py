#!/usr/bin/env python3
"""The reader of a save's events, on made-up bytes (tools/events-in-saves.py): no game file is read."""
import runpy
import struct
import unittest
from pathlib import Path

READER = runpy.run_path(str(Path(__file__).with_name("events-in-saves.py")))


def packed(records, order, tag=(0x32dc, 0x4e99, 1001), size=2191):
    """A collection of so many slots, of which those named are taken, listed in an order."""
    capacity = max(records) + 1
    out = struct.pack(f"<{len(tag)}I", *tag) + struct.pack("<7I", 0, 6, 10, 20, capacity, len(records), 0)
    links = {slot: (0, order[at - 1] if at else 0, order[at + 1] if at + 1 < len(order) else 0) for at, slot in enumerate(order)}
    table = b"".join(struct.pack("<3I", *links.get(slot, (0, 0, 0))) for slot in range(capacity))
    out += struct.pack("<3I", 1, 0, 0) + struct.pack("<3I", 0, 0, 0)
    out += struct.pack("<3I", 1, order[0], order[-1]) + table + struct.pack("<3I", 0, 0, 0)
    mask = bytearray(b"\0" * (capacity + 8 >> 3))
    for slot in range(capacity):
        if slot not in records:
            mask[slot // 8] |= 1 << slot % 8
    out += bytes(mask)
    for slot in sorted(records):
        out += b"\0" * 6 + struct.pack("<H", size) + records[slot]
    return b"lead" + out


def event(slot, text=b"", **words):
    record = bytearray(2191)
    struct.pack_into("<i", record, 0x14, slot)
    record[0xe0:0xe0 + len(text)] = text
    for name, value in words.items():
        struct.pack_into("<i", record, READER[name], value)
    return bytes(record)


class Reading(unittest.TestCase):
    def test_events_come_by_their_slots_and_in_the_order_of_their_list(self):
        events = {1: event(1), 3: event(3, DONE=1, LOOKED=5), 4: event(4)}
        found, order, _ = READER["collection"](packed(events, [3, 1, 4]), *READER["EVENTS"])
        self.assertEqual((found, order), (events, [3, 1, 4]))
        self.assertEqual([READER["word"](found[3], READER[name]) for name in ("DONE", "LOOKED", "HAPPENED")], [1, 5, 0])

    def test_a_file_without_events_is_refused(self):
        with self.assertRaises(READER["Unfit"]):
            READER["collection"](b"nothing here" * 9, *READER["EVENTS"])

    def test_what_moves_in_play_does_not_make_another_event(self):
        same = READER["of_the_map"]
        self.assertEqual(same(event(2, b"Which? ", DONE=1, LOOKED=9), event(2, b"Which? ")), (True, False))
        self.assertEqual(same(event(2, b"Which?"), event(2, b"Which? ")), (True, True), "a question that was asked")
        self.assertEqual(same(event(2, b"What?"), event(2, b"Which?"))[0], False)
        self.assertEqual(same(event(2), event(3))[0], False)

    def test_a_locomotive_with_another_number_is_told_from_another_effect(self):
        words = lambda *all: struct.pack(f"<{len(all)}i", *all)
        renumbered = READER["renumbered"]
        self.assertEqual(renumbered(words(1, 288, 7), words(1, 286, 7)), [[286, 288]])
        self.assertEqual(renumbered(words(1, 7), words(1, 7)), [])
        self.assertIsNone(renumbered(words(1, 8), words(1, 7)))
        self.assertIsNone(renumbered(words(1), words(1, 7)))

    def test_a_table_gives_its_entries_that_are_not_0(self):
        table = bytearray(READER["COMPANY"] + 4 * READER["KINDS"])
        for kind, number in ((0, 3), (43, 1), (613, -99)):
            struct.pack_into("<i", table, READER["COMPANY"] + 4 * kind, number)
        self.assertEqual(READER["entries"](table, READER["COMPANY"]), {"0": 3, "43": 1, "613": -99})


if __name__ == "__main__":
    unittest.main()
