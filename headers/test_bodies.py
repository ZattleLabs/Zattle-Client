"""No network. Recorded blocks, a stand-in node and the real zattle-blocks program."""
import json
import os
from pathlib import Path
import socket
import struct
import tempfile
import threading
import unittest

import bodies
import catchup
import follow
import peer

ROOT = Path(__file__).resolve().parent.parent
BINARY = os.environ.get("ZATTLE_BLOCKS", str(ROOT / "blocks/target/debug/zattle-blocks"))
FIRST = 3_685_000
RAW = {h: bytes.fromhex((ROOT / f"fixtures/blocks/{h}.hex").read_text()) for h in range(FIRST, FIRST + 5)}


def wire(raw):
    return peer.digest(raw[:peer.HEADER])


ROWS = [(h, wire(raw)[::-1].hex(), 0) for h, raw in sorted(RAW.items(), reverse=True)]


def node(blocks, limit=1 << 30):
    """Answers getdata with what `blocks` holds under a hash, or notfound. Like Zebra it silently
    ends an answer once `limit` bytes are out."""
    ours, theirs = socket.socketpair()

    def serve():
        with theirs:
            p = peer.Peer(theirs, 5)
            try:
                while True:
                    _, q = p.wait(b"getdata")
                    sent = 0
                    for i in range(q[0]):
                        kind, digest = q[1 + 36 * i:5 + 36 * i], q[5 + 36 * i:37 + 36 * i]
                        assert kind == struct.pack("<I", 2)
                        if sent >= limit:
                            break
                        if digest in blocks:
                            sent += len(blocks[digest])
                            p.send(b"block", blocks[digest])
                        else:
                            p.send(b"notfound", b"\1" + kind + digest)
            except (peer.Misbehaved, OSError):
                pass
    threading.Thread(target=serve, daemon=True).start()
    return peer.Peer(ours, 5)


ALL = {wire(raw): raw for raw in RAW.values()}


START = json.loads(catchup.START.read_text())
EMPTY = dict(states=[START], blocks=dict(first=FIRST, last=FIRST - 1, checked=0, covered=0, skipped=0,
                                         transactions=0, bytes=0, versions={}))
CHAIN = ROWS + [(FIRST - 1, START["hash"], 0)]


def run(record, nodes, rows=CHAIN, **more):
    return bodies.follow(BINARY, record, rows, map(node, nodes), **more)


def numbers(record):
    b = record["blocks"]
    return b["last"] - FIRST + 1, b["checked"], b["covered"], b["added"], b["behind"]


class Bodies(unittest.TestCase):
    def test_all_blocks_of_a_run(self):
        r = run(EMPTY, [ALL])
        # The first block of an upgrade is covered without its signatures.
        self.assertEqual(numbers(r), (5, 5, 4, 5, 0))
        self.assertEqual(r["blocks"]["bytes"], sum(map(len, RAW.values())))
        self.assertEqual(r["blocks"]["transactions"], sum(r["blocks"]["versions"].values()))
        self.assertEqual([s["height"] for s in r["states"]], [FIRST + 4, FIRST - 1])
        # Survives a trip through the file, and there is nothing left to do.
        again = run(json.loads(json.dumps(r)), [ALL])
        self.assertEqual(numbers(again), (5, 5, 4, 0, 0))
        self.assertEqual(again["states"], r["states"])

    def test_steps_and_limits(self):
        r = run(EMPTY, [ALL], most=2)
        self.assertEqual(numbers(r), (2, 2, 1, 2, 3))
        r = run(r, [ALL, ALL], per_node=1)
        self.assertEqual(numbers(r)[0], 5)

    def test_silently_shortened_answers_are_asked_for_again(self):
        r = bodies.follow(BINARY, EMPTY, CHAIN, [node(ALL, 1)])
        self.assertEqual(numbers(r), (5, 5, 4, 5, 0))

    def test_changed_signatures_are_noticed(self):
        # The last bytes of this block belong to a proof or signature, so the IDs stay the same.
        bad = bytearray(RAW[FIRST + 2])
        bad[-3] ^= 1
        r = run(EMPTY, [{**ALL, wire(bad): bytes(bad)}])
        self.assertEqual(numbers(r), (2, 2, 1, 2, 3))
        # The next node, or the next run, goes on at the same block.
        self.assertEqual(numbers(run(r, [ALL]))[:3], (5, 5, 4))
        self.assertEqual(numbers(run(EMPTY, [{**ALL, wire(bad): bytes(bad)}, ALL]))[:3], (5, 5, 4))

    def test_missing_blocks_end_the_stretch(self):
        part = {k: v for k, v in ALL.items() if v != RAW[FIRST + 3]}
        self.assertEqual(numbers(run(EMPTY, [part, {}])), (3, 3, 2, 3, 2))

    def test_unasked_blocks_are_refused(self):
        class Wrong(dict):
            def __contains__(self, key):
                return True

            def __getitem__(self, key):
                return RAW[FIRST + 3]
        self.assertEqual(numbers(run(EMPTY, [Wrong()], rows=CHAIN[-2:]))[1], 0)

    def test_a_replaced_block_sends_the_run_back(self):
        r = run(run(EMPTY, [ALL], most=3), [ALL])
        # As if block 5 of the last run had been replaced: only the older state fits our chain now.
        rows = [(h, "f" * 64 if h == FIRST + 4 else d, t) for h, d, t in CHAIN]
        self.assertEqual([s["height"] for s in bodies.usable(r, rows)], [FIRST + 2, FIRST - 1])
        # Heights that come again are not counted twice.
        r["states"] = r["states"][1:]
        self.assertEqual(numbers(run(r, [ALL]))[:3], (5, 5, 4))
        with self.assertRaises(RuntimeError):
            run(r, [ALL], rows=[(1, "0" * 64, 0)])

    def test_a_forged_state_only_does_harm_to_itself(self):
        r = run(EMPTY, [ALL], most=3)
        forged = json.loads(json.dumps(r))
        peak = next(iter(forged["states"][0]["peaks"]))
        text = forged["states"][0]["peaks"][peak]
        forged["states"][0]["peaks"][peak] = text[:20] + ("0" if text[20] != "0" else "1") + text[21:]
        self.assertEqual(numbers(run(forged, [ALL]))[3], 0)

    def test_runs_go_on_from_the_published_record(self):
        class Chain:
            def tail(self, n):
                return CHAIN[:n]
        real = follow.RECORD
        with tempfile.TemporaryDirectory() as tmp:
            published, follow.RECORD = Path(tmp, "blocks.json"), Path(tmp, "committed.json")
            try:
                follow.RECORD.write_text(json.dumps(EMPTY))
                go = lambda: follow.blocks(Chain(), BINARY, published, [node(ALL)])
                self.assertEqual(numbers(go())[3], 5)
                half = run(EMPTY, [ALL], most=3)
                published.write_text(json.dumps(half))
                self.assertEqual(numbers(go()), (5, 5, 4, 2, 0))
                # Damaged, or on another chain: back to the committed one.
                published.write_text("{")
                self.assertEqual(numbers(go())[3], 5)
                half["states"] = [{**half["states"][0], "hash": "0" * 64}]
                published.write_text(json.dumps(half))
                self.assertEqual(numbers(go())[3], 5)
            finally:
                follow.RECORD = real

    def test_open_lines_come_first_then_new_ones(self):
        called = []

        def connect(address):
            called.append(address)
            if address == "a":
                raise ConnectionResetError
            return node(ALL)
        r = bodies.follow(BINARY, EMPTY, CHAIN, bodies.lines([node(ALL)], "ab", connect))
        self.assertEqual((numbers(r)[1], called), (5, []))
        # The open line knows no blocks, "a" hangs up, "b" helps.
        r = bodies.follow(BINARY, EMPTY, CHAIN, bodies.lines([node({})], "abc", connect))
        self.assertEqual((numbers(r)[1], called), (5, ["a", "b"]))


class Catchup(unittest.TestCase):
    def test_headers_have_to_reach_the_committed_ones(self):
        headers = [RAW[FIRST + i][:peer.HEADER] for i in range(5)]
        real, follow.FIRST = follow.FIRST, FIRST + 3
        answers = {"wrong": headers[:2] + headers[:1], "short": headers[:2], "good": headers[:3]}

        def ask(address, locator, most):
            if address == "dead":
                raise ConnectionResetError
            self.assertEqual((locator, most), ([bytes.fromhex(START["hash"])[::-1]], 3))
            return answers[address], peer.Peer(socket.socketpair()[0])
        try:
            rows = catchup.rows(START, ask, ["dead", "wrong", "short", "good"], headers[3:])
            self.assertEqual(rows, sorted(CHAIN))
            with self.assertRaises(SystemExit):
                catchup.rows(START, ask, ["short"], headers[3:])
        finally:
            follow.FIRST = real


if __name__ == "__main__":
    unittest.main()
