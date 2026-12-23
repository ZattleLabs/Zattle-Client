import unittest
from watch import MAX_BRIDGE, URL, collect, missing, update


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

    def test_gap_is_logged(self):
        state = update(self.old, window(7, 8), 20)
        self.assertEqual(state["gaps"], [dict(first=4, last=6, at=20)])
        self.assertEqual(state["polls"], [10, 20])
        later = update(state, window(8, 9), 30)
        self.assertEqual(later["gaps"], state["gaps"])

    def provider(self, tip, replaced=()):
        calls = []

        def fetch(url):
            calls.append(url)
            ids = range(max(0, tip-99), tip+1)
            if url != URL:
                a, b = url.split("id(")[1].split(")")[0].split("..")
                ids = range(int(a), int(b)+1)
            rows = window(*ids)
            for row in rows:
                if row["id"] in replaced:
                    row["hash"] = "e"*64
            return rows
        return fetch, calls

    def test_outage_is_bridged(self):
        old = update({}, window(*range(1000, 1100)), 10)
        fetch, calls = self.provider(1550)
        state = update(old, collect(old, fetch), 20)
        self.assertEqual((state["added"], state["overlap"], state["gaps"]), (451, 10, []))
        self.assertEqual((len(state["blocks"]), state["height"], len(calls)), (100, 1550, 5))

    def test_bridge_still_sees_a_changed_hash(self):
        old = update({}, window(*range(1000, 1100)), 10)
        fetch, _ = self.provider(1300, replaced={1098, 1099})
        event = update(old, collect(old, fetch), 20)["lastEvent"]
        self.assertEqual((event["kind"], event["height"], event["count"]), ("hash change", 1098, 2))

    def test_long_outage_stays_a_gap(self):
        old = update({}, window(*range(1000, 1100)), 10)
        fetch, calls = self.provider(1100+MAX_BRIDGE+100)
        state = update(old, collect(old, fetch), 20)
        self.assertEqual((len(calls), state["gaps"][0]["last"]), (1, 1100+MAX_BRIDGE))

    def test_no_extra_requests_when_windows_meet(self):
        self.assertEqual(missing(self.old, window(3, 4)), [])
        self.assertEqual(missing({}, window(3, 4)), [])


if __name__ == "__main__":
    unittest.main()
