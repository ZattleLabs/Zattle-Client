"""Checks mainnet headers in a straight line from genesis to a target height.

    python3 headers/history.py <zattle-chain binary> <state> <target height>

Run it again with the same state to go on. The headers themselves are not kept.
"""
from pathlib import Path
import random
import re
import socket
import subprocess
import sys
import tempfile
import time

import follow
import peer

ROOT = Path(__file__).resolve().parent.parent
GENESIS = ROOT / "fixtures" / "chain-genesis.hex"
CHECKPOINTS = ROOT / "fixtures" / "checkpoints.txt"
CHUNK = 8_000       # headers per check, 50 messages
PER_NODE = 200_000  # then another node takes over, so that no volunteer carries everything
ATTEMPTS = 300


class Walk:
    def __init__(self, binary, state):
        self.binary, self.state = binary, state
        self.checked = self.met = 0
        self.height, self.hash, self.work = 0, "", ""

    def add(self, headers):
        """Returns the refusal, if any. Valid headers before it count."""
        with tempfile.NamedTemporaryFile() as file:
            file.write(b"".join(headers))
            file.flush()
            done = subprocess.run([self.binary, "walk", self.state, file.name, CHECKPOINTS],
                                  capture_output=True, text=True)
        m = re.fullmatch(r"height (\d+) ([0-9a-f]{64}) work (0x[0-9a-f]+) added (\d+) checkpoints (\d+)\n", done.stdout)
        if not m:
            raise RuntimeError(done.stderr.strip() or "no answer from the checker")
        self.height, self.hash, self.work = int(m[1]), m[2], m[3]
        self.checked += int(m[4])
        self.met += int(m[5])
        return done.stderr.strip() if done.returncode else None

    def start(self):
        new = [] if Path(self.state).exists() else [bytes.fromhex(GENESIS.read_text().split()[0])]
        error = self.add(new)
        if error:
            raise RuntimeError(error)


def connect(address):
    sock = socket.create_connection((address, peer.PORT), timeout=6)
    node = peer.Peer(sock, 30)
    try:
        node.handshake()
    except BaseException:
        sock.close()
        raise
    return node


def walk(state, target, addresses, connect, clock=time.monotonic):
    """Goes on with node after node. Returns seconds spent waiting for nodes and checking."""
    waiting = checking = 0.0
    used = 0
    for address in addresses:
        if state.height >= target:
            break
        try:
            node = connect(address)
        except (OSError, peer.Misbehaved):
            continue
        used += 1
        first = state.height
        with node.sock:
            while state.height < target and state.height - first < PER_NODE:
                node.extend(180)
                want = min(CHUNK, target - state.height)
                t = clock()
                try:
                    got = node.fetch([bytes.fromhex(state.hash)[::-1]], want)[:want]
                except (OSError, peer.Misbehaved) as e:
                    print("node left:", type(e).__name__, e if isinstance(e, peer.Misbehaved) else "", flush=True)
                    break
                finally:
                    waiting += clock() - t
                if not got:
                    print("node has nothing after our last header", flush=True)
                    break
                t = clock()
                error = state.add(got)
                checking += clock() - t
                if error:
                    print("refused:", error, flush=True)
                    break
        print(f"node {used}: {node.agent or 'unknown'}, height {first} to {state.height}, "
              f"waiting {waiting:.0f} s, checking {checking:.0f} s", flush=True)
    return used, waiting, checking


def addresses(rng):
    for _ in range(ATTEMPTS // 50):
        yield from peer.find(rng)
        time.sleep(5)


def main(binary, state, target):
    target, started = int(target), time.monotonic()
    w = Walk(binary, state)
    w.start()
    print("start at", w.height, w.hash, flush=True)
    used, waiting, checking = walk(w, target, addresses(random.SystemRandom()), connect)
    print(f"height {w.height}\nhash {w.hash}\ntotal work {w.work}\nchecked in this run {w.checked}\n"
          f"checkpoints met {w.met}\nnodes used {used}\nseconds {time.monotonic() - started:.0f}, "
          f"waiting for nodes {waiting:.0f}, checking {checking:.0f}\nstate {Path(state).stat().st_size} bytes")
    if w.height == follow.FIRST + follow.TRUSTED - 1:
        ours = peer.digest(bytes.fromhex(follow.FIXTURE.read_text().split()[follow.TRUSTED - 1]))[::-1].hex()
        if w.hash != ours:
            sys.exit("This is not the block the live check starts from.")
        print("reached the start of the live check, same hash")
    if w.height < target:
        sys.exit("Target not reached. Run again to go on.")


if __name__ == "__main__":
    main(*sys.argv[1:])
