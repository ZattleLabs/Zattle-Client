import contextlib
import io
from pathlib import Path
import unittest

import peer
import stale

LINES = [bytes.fromhex(x) for x in
         (Path(__file__).resolve().parent.parent / "fixtures" / "reorg-3710468.hex").read_text().split()]
CHAIN = LINES[:113] + LINES[114:]
BEFORE, LOSER = LINES[0][4:36], LINES[113]


class Socket:
    def close(self):
        pass


class Node:
    """Knows the recorded chain. `block` is what it sends for the losing hash."""

    def __init__(self, chain=CHAIN, block=LOSER + b"body"):
        self.chain, self.block, self.agent, self.sock = chain, block, "/test/", Socket()

    def blocks(self, hashes):
        return {hashes[0]: self.block} if self.block else {}

    def fetch(self, locator, most):
        return self.chain[:most]


class Stale(unittest.TestCase):
    def ask(self, *nodes):
        with contextlib.redirect_stdout(io.StringIO()):
            return stale.collect(nodes, lambda n: n, BEFORE, peer.digest(LOSER))

    def test_two_nodes_agree(self):
        self.assertEqual(list(self.ask(Node(block=None), Node(), Node())), LINES)

    def test_one_node_is_not_enough(self):
        with self.assertRaises(SystemExit):
            self.ask(Node(), Node(block=None))

    def test_unusable_answers_do_not_count(self):
        other = CHAIN[:-1] + [LOSER]
        for bad in (Node(CHAIN[1:]), Node(CHAIN[:100]), Node(block=CHAIN[113]), Node(block=CHAIN[50]), Node(other)):
            with self.assertRaises(SystemExit):
                self.ask(Node(), bad)


if __name__ == "__main__":
    unittest.main()
