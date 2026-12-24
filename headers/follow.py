"""Follows the mainnet header chain: public nodes in, checked journal and a summary out.

    python3 headers/follow.py <zattle-chain> <zattle-blocks> <journal> <summary.json> <record.json>
"""
import json
import os
from pathlib import Path
import random
import re
import subprocess
import sys
import tempfile
import time
from urllib.request import urlopen

import bodies
import peer

ROOT = Path(__file__).resolve().parent.parent
FIXTURE = ROOT / "fixtures" / "chain-recent.hex"
FIRST, TRUSTED = 3_707_751, 113
RECORD = ROOT / "fixtures" / "nu8-record.json"
OBSERVER = "https://raw.githubusercontent.com/ZattleLabs/Zattle-Client/refs/heads/observer-data/state.json"
WANTED = 3      # nodes that have to answer before the run ends
ATTEMPTS = 200  # nodes tried at most
ROUNDS = 4      # times the seeds are asked again while answers are missing
PATIENCE = 300  # seconds after which no further node is tried
OVERLAP = 10    # known headers every node repeats, so that it confirms or contradicts them
MOST = 40_000   # headers taken from one node


class Chain:
    """The Rust program. It alone decides what is valid."""

    def __init__(self, binary, journal):
        self.binary, self.journal = binary, journal

    def run(self, *args):
        return subprocess.run([self.binary, *map(str, args)], capture_output=True, text=True)

    def ok(self, *args):
        done = self.run(*args)
        if done.returncode:
            raise RuntimeError(done.stderr.strip())
        return done.stdout

    def start(self):
        """Opens the journal, or starts again from the headers in this repository."""
        lines = FIXTURE.read_text().split()
        anchor = peer.digest(bytes.fromhex(lines[TRUSTED - 1]))[::-1].hex()
        fresh = not Path(self.journal).exists()
        if fresh:
            with tempfile.TemporaryDirectory() as tmp:
                file = Path(tmp, "start")
                file.write_text("\n".join(lines[:TRUSTED]))
                self.ok("create", self.journal, FIRST, file)
        if f"trusted up to {FIRST + TRUSTED - 1} {anchor}\n" not in self.ok("status", self.journal):
            raise RuntimeError("journal does not start at the committed headers")
        return fresh

    def tail(self, n):
        """Best chain, newest first, as (height, hash, time)."""
        rows = [line.split() for line in self.ok("tail", self.journal, n).splitlines()]
        return [(int(h), digest, int(t)) for h, digest, t in rows]

    def add(self, headers):
        """Imports headers until the first refusal. Returns what changed and the refusal, if any."""
        with tempfile.TemporaryDirectory() as tmp:
            file = Path(tmp, "headers")
            file.write_text("\n".join(h.hex() for h in headers) + "\n")
            done = self.run("import", self.journal, file)
        added, reorgs = 0, []
        for line in done.stdout.splitlines():
            m = re.fullmatch(r"([0-9a-f]{64}) (extended|side branch|reorg, undo (\d+) apply (\d+))", line)
            if m:
                added += 1
                if m[3]:
                    reorgs.append(dict(tip=m[1], undo=int(m[3]), apply=int(m[4])))
        return added, reorgs, done.stderr.strip() if done.returncode else None


def locator(rows):
    """Hashes in wire order: ten blocks back first, then in doubling steps, then the oldest."""
    picks, step, at = [], 1, min(OVERLAP, len(rows) - 1)
    while at < len(rows):
        picks.append(at)
        at, step = at + step, step * 2
    if picks[-1] != len(rows) - 1:
        picks.append(len(rows) - 1)
    return [bytes.fromhex(rows[i][1])[::-1] for i in picks]


def addresses(rng):
    """Seeds answer with another selection each time, so asking again finds other nodes."""
    seen, end = set(), time.monotonic() + PATIENCE
    for _ in range(ROUNDS):
        for a in peer.find(rng):
            if time.monotonic() > end or len(seen) == ATTEMPTS:
                return
            if a not in seen:
                seen.add(a)
                yield a


def follow(chain, addresses, ask, now):
    """Also returns the connections of the nodes that answered, for the blocks."""
    asked = added = refused = 0
    reorgs, last, good = [], [], []
    for address in addresses:
        asked += 1
        try:
            got, node = ask(address, locator(chain.tail(1001)), MOST)
        except (OSError, peer.Misbehaved) as e:
            print("no answer:", type(e).__name__, e if isinstance(e, peer.Misbehaved) else "")
            continue
        if not got:
            print("no answer: node knows none of our recent headers or is behind")
            node.sock.close()
            continue
        new, changes, error = chain.add(got)
        print(f"{len(got)} headers, {new} new" + (f", refused: {error}" if error else ""))
        added += new
        reorgs += [dict(c, at=now) for c in changes]
        if error:
            refused += 1
            node.sock.close()
            continue
        last.append(peer.digest(got[-1])[::-1].hex())
        good.append(node)
        if len(last) == WANTED:
            break
    best = {digest for _, digest, _ in chain.tail(1001)}
    return dict(added=added, reorgs=reorgs, good=good,
                nodes=dict(wanted=WANTED, asked=asked, answered=len(last), agreed=sum(h in best for h in last), refused=refused))


def compare(rows, state):
    """Heights that the explorer sample and our own chain both hold."""
    ours = {h: digest for h, digest, _ in rows}
    both = [b for b in state["blocks"] if b["height"] in ours]
    return dict(heights=len(both), different=sum(b["hash"] != ours[b["height"]] for b in both))


def sample():
    with urlopen(OBSERVER, timeout=15) as r:
        return json.loads(r.read(1_000_000))


def replace(path, text):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(text)
    os.replace(tmp, path)


def summary(chain, old, result, compared, blocks, now):
    rows = chain.tail(20)
    height, digest, stamp = rows[0]
    return dict(
        checked=now,
        start=dict(height=FIRST + TRUSTED - 1),
        tip=dict(height=height, hash=digest, time=stamp),
        headers=height - (FIRST + TRUSTED - 1),
        added=result["added"], nodes=result["nodes"], compared=compared, blocks=blocks,
        reorgs=(old.get("reorgs", []) + result["reorgs"])[-20:],
        runs=(old.get("runs", []) + [now])[-144:],
        recent=[dict(height=h, hash=d, time=t) for h, d, t in rows],
    )


def read(record, tip):
    """The published record, or the committed one if it is missing or unusable."""
    for file in (record, RECORD):
        try:
            found = json.loads(Path(file).read_text())
            back = tip - min(s["height"] for s in found["states"]) + 1
            yield found, back
        except (OSError, ValueError, KeyError, TypeError) as e:
            print("record not read:", file, type(e).__name__)


def blocks(chain, checker, record, nodes):
    tip = chain.tail(1)[0][0]
    for found, back in read(record, tip):
        rows = chain.tail(back)
        if bodies.usable(found, rows):
            return bodies.follow(checker, found, rows, nodes)
    raise RuntimeError("no usable record")


def main(binary, checker, journal, out, record):
    now, out = int(time.time()), Path(out)
    old = json.loads(out.read_text()) if out.exists() else {}
    chain = Chain(binary, journal)
    if chain.start():
        print("new journal from the committed start")
    more = addresses(random.SystemRandom())
    result = follow(chain, more, peer.ask, now)
    if not result["nodes"]["answered"]:
        sys.exit("No node answered. Summary unchanged.")
    try:
        compared = compare(chain.tail(1001), sample())
    except (OSError, ValueError, KeyError, TypeError) as e:
        print("no comparison:", type(e).__name__)
        compared = None
    compared_blocks = blocks(chain, checker, record, bodies.lines(result["good"], more, peer.connect))
    text = json.dumps(summary(chain, old, result, compared, compared_blocks["blocks"], now), indent=2) + "\n"
    replace(Path(record), json.dumps(compared_blocks, indent=1) + "\n")
    replace(out, text)
    print(text)


if __name__ == "__main__":
    main(*sys.argv[1:])
