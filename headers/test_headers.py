"""No network. A local socket plays the node, the real Rust program judges the headers."""
import os
from pathlib import Path
import random
import socket
import struct
import subprocess
import tempfile
import threading
import unittest

import follow
import peer

ROOT = Path(__file__).resolve().parent.parent
BINARY = os.environ.get("ZATTLE_CHAIN", str(ROOT / "chain/target/debug/zattle-chain"))
RAW = [bytes.fromhex(x) for x in follow.FIXTURE.read_text().split()]
NEXT = RAW[follow.TRUSTED:]


def pack(headers):
    return bytes([len(headers)]) + b"".join(h + b"\0" for h in headers)


def node(chain, version=peer.VERSION, noise=(), per=peer.PER_MESSAGE):
    """Serves `chain` over a socket pair the way a full node answers getheaders."""
    ours, theirs = socket.socketpair()
    place = {peer.digest(h): i for i, h in enumerate(chain)}

    def serve():
        with theirs:
            p = peer.Peer(theirs, 10)
            try:
                p.wait(b"version")
                p.send(b"version", struct.pack("<i", version) + bytes(100))
                p.send(b"verack")
                for command, payload in noise:
                    p.send(command, payload)
                while True:
                    _, q = p.wait(b"getheaders")
                    assert struct.unpack("<I", q[:4])[0] == min(version, peer.VERSION)
                    known = [q[5 + 32 * i:37 + 32 * i] for i in range(q[4])]
                    at = next((place[h] + 1 for h in known if h in place), 0)
                    p.send(b"headers", pack(chain[at:at + per]))
            except (peer.Misbehaved, OSError):
                pass
    threading.Thread(target=serve, daemon=True).start()
    return ours


def line():
    """A connection nobody talks on."""
    return peer.Peer(socket.socketpair()[0])


def ask(chain, **how):
    def run(address, locator, most):
        p = peer.Peer(node(chain, **how), 5)
        p.handshake()
        return p.fetch(locator, most), p
    return run


class Messages(unittest.TestCase):
    def test_a_recorded_layout(self):
        # Layout from the protocol: magic, padded command, length, checksum of the empty payload.
        self.assertEqual(peer.message(b"verack").hex(), "24e9276476657261636b000000000000000000005df6e0e2")
        self.assertEqual(len(peer.version(0, bytes(8))), 4 + 8 + 8 + 26 + 26 + 8 + 1 + len(peer.AGENT) + 4 + 1)

    def test_malformed_headers_messages(self):
        good = pack(NEXT[:2])
        self.assertEqual(peer.headers(good), NEXT[:2])
        self.assertEqual(peer.headers(b"\0"), [])
        for bad in (b"", good[:-1], good + b"\0", bytes([161]) + good[1:], good[:-1] + b"\1"):
            with self.assertRaises(peer.Misbehaved):
                peer.headers(bad)

    def test_hostile_frames(self):
        ok = peer.message(b"headers", pack(NEXT[:1]))
        for bad in (b"\0" * 24, ok[:-1] + bytes([ok[-1] ^ 1]), ok[:100],
                    ok[:16] + struct.pack("<I", 1 << 31) + ok[20:24]):
            ours, theirs = socket.socketpair()
            with ours:
                with theirs:
                    theirs.sendall(bad)
                with self.assertRaises(peer.Misbehaved):
                    peer.Peer(ours, 2).receive()

    def test_only_one_public_address_per_network(self):
        real = peer.socket.getaddrinfo
        peer.socket.getaddrinfo = lambda *a: [(0, 0, 0, "", (x, 0)) for x in
                                              ("8.8.8.8", "8.8.4.4", "1.1.1.1", "10.0.0.1", "127.0.0.1", "169.254.169.254")]
        try:
            found = peer.find(random.Random(1))
        finally:
            peer.socket.getaddrinfo = real
        self.assertEqual(sorted(a[0] for a in found), ["1", "8"])


class Session(unittest.TestCase):
    def test_long_answers_are_joined(self):
        start = [peer.digest(RAW[0])]
        real, peer.PER_MESSAGE = peer.PER_MESSAGE, 50
        try:
            got = ask(RAW, per=50, noise=[(b"ping", bytes(8)), (b"inv", b"\0")])("", start, 1000)
        finally:
            peer.PER_MESSAGE = real
        self.assertEqual(got[0], RAW[1:])

    def test_outdated_nodes_are_left(self):
        with self.assertRaises(peer.Misbehaved):
            ask(RAW, version=170_160)("", [bytes(32)], 10)

    def test_gaps_are_noticed(self):
        with self.assertRaises(peer.Misbehaved):
            ask(RAW[:120] + RAW[121:])("", [peer.digest(RAW[112])], 100)


class Follow(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.chain = follow.Chain(BINARY, Path(self.tmp.name, "journal"))
        self.assertTrue(self.chain.start())

    def run_with(self, *asks):
        return follow.follow(self.chain, list(range(len(asks))), lambda i, *a: asks[i]("", *a), 5)

    def test_nodes_extend_and_confirm(self):
        result = self.run_with(ask(RAW[:-3]), ask(RAW), ask(RAW))
        self.assertEqual((result["added"], result["reorgs"]), (16, []))
        self.assertEqual(result["nodes"], dict(wanted=3, asked=3, answered=3, agreed=3, refused=0))
        self.assertEqual(len(result["good"]), 3)
        self.assertEqual(self.chain.tail(1)[0][0], 3_707_879)
        # Next run: nothing new, still confirmed. The journal is found again.
        self.assertFalse(self.chain.start())
        again = self.run_with(ask(RAW))
        self.assertEqual((again["added"], again["nodes"]["agreed"]), (0, 1))

    def test_a_lying_node_changes_nothing(self):
        # Cheap work, an altered time, and a real but unrelated header.
        bad = bytearray(RAW[113])
        bad[104:108] = struct.pack("<I", 0x1f07ffff)
        late = bytearray(RAW[113])
        late[100] ^= 1
        for fake in (bytes(bad), bytes(late), RAW[120]):
            result = self.run_with(lambda *a, fake=fake: ([fake], line()))
            self.assertEqual(result["nodes"], dict(wanted=3, asked=1, answered=0, agreed=0, refused=1))
            self.assertEqual(result["added"], 0)
        self.assertEqual(self.chain.tail(1)[0][0], 3_707_863)
        # An honest node afterwards still gets through.
        self.assertEqual(self.run_with(ask(RAW))["added"], 16)

    def test_silent_nodes_do_not_count(self):
        def silent(*a):
            raise peer.Misbehaved("closed the connection")
        result = self.run_with(silent, lambda *a: ([], line()), ask(RAW))
        self.assertEqual(result["nodes"], dict(wanted=3, asked=3, answered=1, agreed=1, refused=0))

    def test_summary_and_comparison(self):
        result = self.run_with(ask(RAW))
        rows = self.chain.tail(1001)
        state = dict(blocks=[dict(height=h, hash=d) for h, d, _ in rows[:5]] + [dict(height=1, hash="x")])
        self.assertEqual(follow.compare(rows, state), dict(heights=5, different=0))
        state["blocks"][0]["hash"] = "0" * 64
        self.assertEqual(follow.compare(rows, state)["different"], 1)
        s = follow.summary(self.chain, dict(runs=[1], reorgs=[dict(at=1)]), result, None, None, 5)
        self.assertEqual((s["headers"], s["tip"]["height"], s["runs"], len(s["recent"])), (16, 3_707_879, [1, 5], 17))

    def test_a_foreign_journal_is_refused(self):
        other = Path(self.tmp.name, "other")
        start = Path(self.tmp.name, "start")
        start.write_text("\n".join(h.hex() for h in RAW[1:114]))
        subprocess.run([BINARY, "create", other, "3707752", start], check=True, capture_output=True)
        with self.assertRaises(RuntimeError):
            follow.Chain(BINARY, other).start()

    def test_seeds_are_asked_again(self):
        rounds = iter([["1.1.1.1", "2.2.2.2"], ["2.2.2.2", "3.3.3.3"], [], ["4.4.4.4"], ["5.5.5.5"]])
        real, peer.find = peer.find, lambda rng: next(rounds)
        try:
            self.assertEqual(list(follow.addresses(None)), ["1.1.1.1", "2.2.2.2", "3.3.3.3", "4.4.4.4"])
        finally:
            peer.find = real

    def test_locator(self):
        rows = [(i, f"{i:064x}", 0) for i in range(1001)]
        picks = [int.from_bytes(h[::-1], "big") for h in follow.locator(rows)]
        self.assertEqual(picks, [10, 11, 13, 17, 25, 41, 73, 137, 265, 521, 1000])
        self.assertEqual(len(follow.locator(rows[:1])), 1)


if __name__ == "__main__":
    unittest.main()
