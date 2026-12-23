import unittest
from watch import update


def window(*heights):
    return [dict(id=h, hash=f"{h:064x}", time="2026-12-01 01:00:00",
                 transaction_count=1) for h in heights]


class Tests(unittest.TestCase):
    def setUp(self):
        self.old = update({}, window(1, 2, 3), 10)

    def test_overlap(self):
        state = update(self.old, window(4, 3, 2), 20)
        self.assertEqual((state["added"], state["overlap"]), (1, 2))

    def test_gap(self):
        self.assertEqual(update(self.old, window(7, 8), 20)["lastEvent"]["count"], 3)

    def test_replacement(self):
        rows = window(2, 3)
        rows[1]["hash"] = "f"*64
        self.assertEqual(update(self.old, rows, 20)["lastEvent"]["height"], 3)

    def test_reject_bad_windows(self):
        for rows in [[], window(1, 2), window(3, 3), window(3, 5), window(-1)]:
            with self.assertRaises(ValueError):
                update(self.old, rows, 20)

    def test_repeated_poll(self):
        self.assertEqual(update(self.old, window(1, 2, 3), 20)["added"], 0)
