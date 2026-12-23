"""No network. The recorded first eleven headers, a stand-in node and the real Rust program."""
from pathlib import Path
import tempfile
import unittest

import history
import peer
from test_headers import BINARY, RAW, node

FIRST = [bytes.fromhex(x) for x in history.GENESIS.read_text().split()]


def connect(chain):
    def run(_):
        p = peer.Peer(node(chain), 5)
        p.handshake()
        return p
    return run


class History(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name, "state")
        self.walk = history.Walk(BINARY, self.path)
        self.walk.start()

    def test_reaches_the_target_in_steps(self):
        self.assertEqual(self.walk.height, 0)
        history.walk(self.walk, 4, "a", connect(FIRST))
        self.assertEqual((self.walk.height, self.walk.checked), (4, 4))
        again = history.Walk(BINARY, self.path)
        again.start()
        self.assertEqual((again.height, again.hash), (4, self.walk.hash))
        real, history.CHUNK = history.CHUNK, 2
        try:
            history.walk(again, 10, "ab", connect(FIRST))
        finally:
            history.CHUNK = real
        self.assertEqual((again.height, again.hash), (10, peer.digest(FIRST[10])[::-1].hex()))

    def test_bad_nodes_do_not_stop_the_walk(self):
        def dead(_):
            raise ConnectionResetError
        wrong = bytearray(FIRST[3])
        wrong[500] ^= 1
        nodes = iter([dead, connect(FIRST[:3] + [bytes(wrong)]), connect(RAW), connect(FIRST[:2]), connect(FIRST)])
        history.walk(self.walk, 10, "abcde", lambda a: next(nodes)(a))
        self.assertEqual(self.walk.height, 10)

    def test_checkpoints_are_sorted_and_start_at_genesis(self):
        rows = [line.split() for line in history.CHECKPOINTS.read_text().splitlines()]
        heights = [int(h) for h, _ in rows]
        self.assertEqual(heights, sorted(set(heights)))
        self.assertEqual(rows[0], ["0", peer.digest(FIRST[0])[::-1].hex()])


if __name__ == "__main__":
    unittest.main()
