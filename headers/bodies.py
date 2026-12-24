"""Fetches the blocks behind checked headers and lets zattle-blocks compare them.

The question is only whether the transactions belong to the header. Nobody checks here whether
they are valid.
"""
from collections import Counter
import struct
import subprocess
import tempfile

import peer

FIRST_RUN = 100   # blocks taken when there is no earlier result
PER_RUN = 250     # most blocks per run. Older ones are left out and counted as skipped


def compare(binary, blocks):
    """`blocks` holds (height, hash in wire order, raw). Returns one (bytes, versions) per fitting
    block and the refusal that ended the list, if any."""
    with tempfile.NamedTemporaryFile() as file:
        for height, digest, raw in blocks:
            file.write(struct.pack("<I", height) + digest + struct.pack("<I", len(raw)) + raw)
        file.flush()
        done = subprocess.run([binary, file.name], capture_output=True, text=True)
    out = []
    for line in done.stdout.splitlines():
        _, size, *versions = line.split()
        out.append((int(size), Counter({v: int(n) for v, n in (x.split("=") for x in versions)})))
    return out, done.stderr.strip() if done.returncode else None


def plan(old, rows, reorgs):
    """Heights still to check, oldest first, and how many are left out for good."""
    if not old:
        return sorted(rows[:FIRST_RUN]), 0
    # Blocks that a reorganization replaced are checked again.
    last = old["last"] - max((r["undo"] for r in reorgs), default=0)
    todo = sorted(r for r in rows if r[0] > last)
    return todo[-PER_RUN:], max(0, rows[0][0] - last - min(len(todo), PER_RUN))


def lines(open_, addresses, connect):
    """Open connections first. If they are not enough, further nodes are called."""
    yield from open_
    for address in addresses:
        try:
            yield connect(address)
        except (OSError, peer.Misbehaved):
            continue


def follow(binary, old, rows, reorgs, nodes):
    """`rows` is the best chain as (height, hash, time), newest first."""
    todo, skipped = plan(old, rows, reorgs)
    result = dict(old or dict(first=todo[0][0], last=todo[0][0] - 1, checked=0, transactions=0, bytes=0,
                              skipped=0, versions={}))
    versions, before = Counter(result["versions"]), result["checked"]
    if skipped and todo:
        result["skipped"] += skipped
        result["last"] = todo[0][0] - 1
    for node in nodes if todo else ():
        node.extend(120)
        with node.sock:
            try:
                while todo:
                    wave = [(h, bytes.fromhex(d)[::-1]) for h, d, _ in todo[:peer.PER_REQUEST]]
                    got = node.blocks([d for _, d in wave])
                    # Only an unbroken stretch counts, so that `last` means every block up to it.
                    ready = []
                    for h, d in wave:
                        if d not in got:
                            break
                        ready.append((h, d, got[d]))
                    if not ready:
                        raise peer.Misbehaved("does not have the next block")
                    fine, error = compare(binary, ready)
                    for size, found in fine:
                        result["checked"] += 1
                        result["bytes"] += size
                        result["transactions"] += found.total()
                        versions += found
                        result["last"] = todo.pop(0)[0]
                    if error:
                        raise peer.Misbehaved(error)
            except (OSError, peer.Misbehaved) as e:
                print("blocks, next node:", type(e).__name__, e if isinstance(e, peer.Misbehaved) else "")
        if not todo:
            break
    result["versions"] = dict(sorted(versions.items()))
    result["added"] = result["checked"] - before
    result["behind"] = len(todo)
    print(f"blocks: {result['added']} compared, {len(todo)} left")
    return result
