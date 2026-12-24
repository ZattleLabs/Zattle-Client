"""Asks one public Zcash mainnet node for headers and blocks. Outbound only.

Everything a node sends is untrusted. This module checks framing and size, nothing else.
The Rust programs in chain/ and blocks/ decide what is valid.
"""
import hashlib
import ipaddress
import os
import re
import socket
import struct
import time

SEEDS = ("mainnet.seeder.zfnd.org", "dnsseed.str4d.xyz", "seeder.zec.rocks",
         "mainnet.seeder.shieldedinfra.net")
PORT = 8233
MAGIC = bytes.fromhex("24e92764")
VERSION = 170_210      # NU8, see ZIP 280
OLDEST = 170_190       # NU7. Older nodes follow another chain.
AGENT = b"/zattle-headers:0.1/"
HEADER = 1487
PER_MESSAGE = 160
PER_REQUEST = 16   # blocks, the most Zebra answers at once
MAX_PAYLOAD = 2 * 1024 * 1024


class Misbehaved(Exception):
    """The node broke the protocol or went silent."""


def digest(data):
    return hashlib.sha256(hashlib.sha256(data).digest()).digest()


def compact(n):
    return bytes([n]) if n < 253 else b"\xfd" + struct.pack("<H", n)


def message(command, payload=b""):
    return MAGIC + command.ljust(12, b"\0") + struct.pack("<I", len(payload)) + digest(payload)[:4] + payload


def version(now, nonce):
    address = bytes(8) + bytes(10) + b"\xff\xff" + bytes(4) + bytes(2)
    return (struct.pack("<iQq", VERSION, 0, now) + address + address + nonce
            + compact(len(AGENT)) + AGENT + struct.pack("<i", 0) + b"\0")


def getheaders(spoken, locator):
    """`locator` holds hashes in wire order, newest first."""
    return struct.pack("<I", spoken) + compact(len(locator)) + b"".join(locator) + bytes(32)


def headers(payload):
    """Splits a headers message. Each header is followed by an empty transaction count."""
    if not payload or payload[0] > PER_MESSAGE:
        raise Misbehaved("too many headers")
    size = HEADER + 1
    if len(payload) != 1 + payload[0] * size:
        raise Misbehaved("odd headers length")
    out = [payload[1 + i * size:1 + (i + 1) * size] for i in range(payload[0])]
    if any(h[-1] for h in out):
        raise Misbehaved("header with transactions")
    return [h[:-1] for h in out]


class Peer:
    def __init__(self, sock, limit=60):
        self.sock, self.end = sock, time.monotonic() + limit
        self.stage, self.agent = "connected", ""

    def send(self, command, payload=b""):
        self.sock.sendall(message(command, payload))

    def exactly(self, n):
        data = bytearray()
        while len(data) < n:
            left = self.end - time.monotonic()
            if left <= 0:
                raise Misbehaved("took too long")
            self.sock.settimeout(min(left, 15))
            part = self.sock.recv(min(n - len(data), 65536))
            if not part:
                raise Misbehaved("closed the connection")
            data += part
        return bytes(data)

    def receive(self):
        head = self.exactly(24)
        if head[:4] != MAGIC:
            raise Misbehaved("other network")
        size, = struct.unpack("<I", head[16:20])
        if size > MAX_PAYLOAD:
            raise Misbehaved("message too large")
        payload = self.exactly(size)
        if digest(payload)[:4] != head[20:]:
            raise Misbehaved("bad checksum")
        return head[4:16].rstrip(b"\0"), payload

    def wait(self, *wanted):
        """Next wanted message. Answers pings on the way, ignores the rest."""
        for _ in range(500):
            command, payload = self.receive()
            if command in wanted:
                return command, payload
            if command == b"ping":
                self.send(b"pong", payload[:8])
        raise Misbehaved("only sent other messages")

    def handshake(self):
        self.send(b"version", version(int(time.time()), os.urandom(8)))
        theirs, seen = None, set()
        while seen != {b"version", b"verack"}:
            command, payload = self.wait(b"version", b"verack")
            if command in seen:
                raise Misbehaved("repeated handshake")
            seen.add(command)
            if command == b"version":
                if len(payload) < 80:
                    raise Misbehaved("short version")
                theirs, = struct.unpack("<i", payload[:4])
                self.stage = "got version"
                self.agent = re.sub(r"[^\w/:.\- ]", "?", payload[81:81 + payload[80]].decode("ascii", "replace"))[:60] if len(payload) > 80 else ""
                self.send(b"verack")
        if theirs < OLDEST:
            raise Misbehaved("outdated node")
        self.spoken, self.stage = min(VERSION, theirs), "ready"

    def extend(self, seconds):
        self.end = time.monotonic() + seconds

    def fetch(self, locator, most):
        """Consecutive headers after the first locator hash the node knows, at most `most`."""
        out = []
        while len(out) < most:
            self.send(b"getheaders", getheaders(self.spoken, locator))
            part = headers(self.wait(b"headers")[1])
            for h in part:
                if out and h[4:36] != digest(out[-1]):
                    raise Misbehaved("headers do not follow each other")
                out.append(h)
            if len(part) < PER_MESSAGE:
                break
            locator = [digest(out[-1])]
        return out

    def blocks(self, hashes):
        """Raw blocks for some of `hashes` (wire order), as {hash: bytes}. A node may leave some out.
        Many stop after about 1 MB per request without a word. They answer in order, so the pong to
        a ping behind the request marks the end."""
        end = os.urandom(8)
        self.send(b"getdata", compact(len(hashes)) + b"".join(struct.pack("<I", 2) + h for h in hashes))
        self.send(b"ping", end)
        open_, out = set(hashes), {}
        while open_:
            command, payload = self.wait(b"block", b"notfound", b"pong")
            if command == b"pong":
                if payload == end:
                    break
                continue
            if command == b"notfound":
                missing = {payload[i + 4:i + 36] for i in range(1, len(payload) - 35, 36)}
                if not missing & open_:
                    raise Misbehaved("odd notfound")
                open_ -= missing
                continue
            block = digest(payload[:HEADER])
            if block not in open_:
                raise Misbehaved("sent a block nobody asked for")
            open_.remove(block)
            out[block] = payload
        return out


def connect(address, limit=60):
    sock = socket.create_connection((address, PORT), timeout=6)
    node = Peer(sock, limit)
    try:
        node.handshake()
    except BaseException:
        sock.close()
        raise
    return node


def ask(address, locator, most):
    """Headers and the open connection. Nodes often refuse a second call right after the first,
    so whoever wants blocks too has to stay on the line."""
    sock = socket.create_connection((address, PORT), timeout=6)
    node = Peer(sock)
    try:
        node.handshake()
        return node.fetch(locator, most), node
    except BaseException:
        sock.close()
        raise
    finally:
        print(f"node {node.agent or 'unknown'}, {node.stage}")


def find(rng):
    """Addresses from the public DNS seeds, shuffled, one per /16 network."""
    found = set()
    for seed in SEEDS:
        try:
            found |= {a[4][0] for a in socket.getaddrinfo(seed, PORT, socket.AF_INET, socket.SOCK_STREAM)}
        except OSError:
            continue
    pick, networks = [], set()
    found = sorted(a for a in found if ipaddress.ip_address(a).is_global)
    rng.shuffle(found)
    for a in found:
        network = re.match(r"\d+\.\d+", a)[0]
        if network not in networks:
            networks.add(network)
            pick.append(a)
    return pick
