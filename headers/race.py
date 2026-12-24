"""Collects blocks that lost a race. A node keeps them for a short while only, so there are two ways:
ask many nodes for known hashes, and listen to new announcements until two blocks share a parent.

    python3 headers/race.py <output.json> <seconds> [<hash> ...]

The output holds headers as nodes sent them, with the time of arrival here. Nothing is judged:
chain/ decides which headers are valid and which branch wins.
"""
import json
from pathlib import Path
import random
import struct
import sys
import threading
import time

import peer

NODES = 24       # connections held open at once
BLOCK = 2


def announced(payload):
    """Block hashes in an inv message, wire order. Oversized or odd messages count as empty."""
    if not payload or payload[0] >= 253 or len(payload) != 1 + 36 * payload[0]:
        return []
    return [payload[i + 4:i + 36] for i in range(1, len(payload), 36)
            if struct.unpack("<I", payload[i:i + 4])[0] == BLOCK]


class Found:
    """Headers by hash, first arrival kept. Shared by all connections."""

    def __init__(self):
        self.lock, self.headers = threading.Lock(), {}

    def add(self, block, agent):
        header = block[:peer.HEADER]
        if len(header) < peer.HEADER:
            return
        with self.lock:
            self.headers.setdefault(peer.digest(header), dict(
                header=header.hex(), seen=round(time.time(), 3), agent=agent, count=0))["count"] += 1

    def races(self):
        """Groups of different blocks with the same parent."""
        by = {}
        with self.lock:
            for digest, v in self.headers.items():
                by.setdefault(v["header"][8:72], []).append(digest)
        return [g for g in by.values() if len(g) > 1]

    def dump(self):
        with self.lock:
            return {h[::-1].hex(): v for h, v in sorted(self.headers.items(), key=lambda x: x[1]["seen"])}


def listen(node, wanted, found, end):
    """One connection: first the known hashes, then every announced block, until `end`."""
    if wanted:
        for block in node.blocks(wanted).values():
            found.add(block, node.agent)
    asked = set()
    while time.monotonic() < end:
        node.extend(300)
        command, payload = node.receive()
        if command == b"ping":
            node.send(b"pong", payload[:8])
        elif command == b"inv":
            new = [h for h in announced(payload) if h not in asked]
            asked.update(new)
            if new:
                node.send(b"getdata", peer.compact(len(new))
                          + b"".join(struct.pack("<I", BLOCK) + h for h in new))
        elif command == b"block" and peer.digest(payload[:peer.HEADER]) in asked:
            found.add(payload, node.agent)


def worker(queue, lock, wanted, found, end, stats):
    while time.monotonic() < end:
        with lock:
            if not queue:
                queue.extend(peer.find(random.SystemRandom()))
            address = queue.pop() if queue else None
        if not address:
            time.sleep(30)
            continue
        node = None
        try:
            node = peer.connect(address)
            with lock:
                stats[node.agent] = stats.get(node.agent, 0) + 1
            listen(node, wanted, found, end)
        except (OSError, peer.Misbehaved, struct.error):
            time.sleep(1)
        finally:
            if node:
                node.sock.close()


def main(output, seconds, *hashes):
    wanted = [bytes.fromhex(h)[::-1] for h in hashes]
    found, queue, lock, stats = Found(), [], threading.Lock(), {}
    start = time.monotonic()
    for _ in range(NODES):
        threading.Thread(target=worker, daemon=True,
                         args=(queue, lock, wanted, found, start + int(seconds), stats)).start()
    while time.monotonic() < start + int(seconds):
        time.sleep(min(60, max(1, start + int(seconds) - time.monotonic())))
        known = sum(h in found.headers for h in wanted)
        print(f"{time.monotonic() - start:.0f} s: {len(found.headers)} blocks, "
              f"{known} of {len(wanted)} known hashes, {len(found.races())} races", flush=True)
        Path(output).write_text(json.dumps(found.dump(), indent=0))
    print("nodes", json.dumps(stats))


if __name__ == "__main__":
    main(*sys.argv[1:])
