"""No network. Recorded blocks, a stand-in node and the real zattle-blocks program."""
import os
from pathlib import Path
import socket
import struct
import threading
import unittest

import bodies
import peer

ROOT = Path(__file__).resolve().parent.parent
BINARY = os.environ.get("ZATTLE_BLOCKS", str(ROOT / "blocks/target/debug/zattle-blocks"))
RAW = {h: bytes.fromhex((ROOT / f"fixtures/blocks/{h}.hex").read_text()) for h in (1, 419200, 2726400, 3708717)}


def wire(raw):
    return peer.digest(raw[:peer.HEADER])


# Newest first, like zattle-chain tail. The heights have gaps, which nothing here depends on.
ROWS = [(h, wire(raw)[::-1].hex(), 0) for h, raw in sorted(RAW.items(), reverse=True)]


def node(blocks):
    """Answers getdata with what `blocks` holds under a hash, or notfound."""
    ours, theirs = socket.socketpair()

    def serve():
        with theirs:
            p = peer.Peer(theirs, 5)
            try:
                while True:
                    _, q = p.wait(b"getdata")
                    for i in range(q[0]):
                        kind, digest = q[1 + 36 * i:5 + 36 * i], q[5 + 36 * i:37 + 36 * i]
                        assert kind == struct.pack("<I", 2)
                        if digest in blocks:
                            p.send(b"block", blocks[digest])
                        else:
                            p.send(b"notfound", b"\1" + kind + digest)
            except (peer.Misbehaved, OSError):
                pass
    threading.Thread(target=serve, daemon=True).start()
    return peer.Peer(ours, 5)


ALL = {wire(raw): raw for raw in RAW.values()}


def follow(old, nodes, rows=ROWS, reorgs=()):
    return bodies.follow(BINARY, old, rows, reorgs, map(node, nodes))


class Bodies(unittest.TestCase):
    def test_all_blocks_of_a_run(self):
        r = follow(None, [ALL])
        self.assertEqual((r["first"], r["last"], r["checked"], r["added"], r["behind"], r["skipped"]),
                         (1, 3708717, 4, 4, 0, 0))
        self.assertEqual((r["transactions"], r["versions"]), (7, {"1": 1, "4": 2, "5": 2, "6": 1, "7": 1}))
        self.assertEqual(r["bytes"], sum(map(len, RAW.values())))
        again = follow(r, [ALL])
        self.assertEqual((again["checked"], again["added"]), (4, 0))

    def test_a_node_with_wrong_transactions_is_left(self):
        bad = bytearray(RAW[419200])
        bad[-20] ^= 1
        r = follow(None, [{**ALL, wire(bad): bytes(bad)}])
        self.assertEqual((r["checked"], r["last"], r["behind"]), (1, 1, 3))
        # The next run goes on behind the last good block.
        self.assertEqual(follow(r, [ALL])["checked"], 4)
        # Or the next node does.
        self.assertEqual(follow(None, [{**ALL, wire(bad): bytes(bad)}, ALL])["checked"], 4)

    def test_missing_blocks_end_the_stretch(self):
        part = {k: v for k, v in ALL.items() if v != RAW[2726400]}
        r = follow(None, [part, {}])
        self.assertEqual((r["checked"], r["last"], r["behind"]), (2, 419200, 2))

    def test_unasked_blocks_are_refused(self):
        class Wrong(dict):
            def __contains__(self, key):
                return True

            def __getitem__(self, key):
                return RAW[2726400]
        r = follow(None, [Wrong()], rows=ROWS[-1:])
        self.assertEqual(r["checked"], 0)

    def test_open_lines_come_first_then_new_ones(self):
        called = []

        def connect(address):
            called.append(address)
            if address == "a":
                raise ConnectionResetError
            return node(ALL)
        r = bodies.follow(BINARY, None, ROWS, [], bodies.lines([node(ALL)], "ab", connect))
        self.assertEqual((r["checked"], called), (4, []))
        # The open line knows no blocks, "a" hangs up, "b" helps.
        r = bodies.follow(BINARY, None, ROWS, [], bodies.lines([node({})], "abc", connect))
        self.assertEqual((r["checked"], called), (4, ["a", "b"]))

    def test_plan(self):
        rows = [(h, "", 0) for h in range(2000, 999, -1)]
        self.assertEqual([len(bodies.plan(None, rows, [])[0]), bodies.plan(None, rows, [])[1]], [100, 0])
        todo, skipped = bodies.plan(dict(last=1990), rows, [])
        self.assertEqual(([t[0] for t in todo], skipped), (list(range(1991, 2001)), 0))
        todo, skipped = bodies.plan(dict(last=500), rows, [])
        self.assertEqual((todo[0][0], len(todo), skipped), (1751, 250, 1250))
        todo, _ = bodies.plan(dict(last=1999), rows, [dict(undo=3)])
        self.assertEqual(todo[0][0], 1997)
        self.assertEqual(bodies.plan(dict(last=2000), rows, []), ([], 0))


if __name__ == "__main__":
    unittest.main()
