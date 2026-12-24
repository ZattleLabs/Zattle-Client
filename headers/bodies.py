"""Fetches the blocks behind checked headers and lets zattle-blocks compare them, transactions,
signatures and proofs included.

The question is only whether every byte belongs to the header. Nobody checks here whether a
transaction is valid.

A record holds the counters and the states of zattle-blocks after the last few runs. It can be
taken from anywhere: a wrong state makes good blocks fail, it never lets a bad one pass.
"""
from collections import Counter
import json
from pathlib import Path
import struct
import subprocess
import tempfile

import peer

PER_RUN = 600   # most blocks per run, the oldest first
KEEP = 8        # states to go back to when a reorganization replaced the newest one


def compare(binary, state, blocks):
    """`blocks` holds (height, hash in wire order, raw). Returns one (bytes, covered, versions) per
    fitting block, the refusal that ended the list, if any, and the state after the last good one."""
    with tempfile.TemporaryDirectory() as tmp:
        file, old, new = (Path(tmp, name) for name in ("blocks", "old", "new"))
        file.write_bytes(b"".join(struct.pack("<I", height) + digest + struct.pack("<I", len(raw)) + raw
                                  for height, digest, raw in blocks))
        old.write_text(json.dumps(state))
        done = subprocess.run([binary, file, old, new], capture_output=True, text=True)
        after = json.loads(new.read_text()) if new.exists() else state
    out = []
    for line in done.stdout.splitlines():
        _, size, cover, *versions = line.split()
        out.append((int(size), cover == "all", Counter({v: int(n) for v, n in (x.split("=") for x in versions)})))
    return out, done.stderr.strip() if done.returncode else None, after


def usable(record, rows):
    """States that end on our best chain, newest first."""
    best = {h: digest for h, digest, _ in rows}
    states = [s for s in record["states"] if best.get(s["height"]) == s["hash"]]
    return sorted(states, key=lambda s: -s["height"])


def lines(open_, addresses, connect):
    """Open connections first. If they are not enough, further nodes are called."""
    yield from open_
    for address in addresses:
        try:
            yield connect(address)
        except (OSError, peer.Misbehaved):
            continue


def follow(binary, record, rows, nodes, most=PER_RUN, per_node=None):
    """Goes on where the record ends. `rows` is the best chain as (height, hash, time), in any
    order, and has to reach back to one of the states. Returns the new record."""
    states = usable(record, rows)
    if not states:
        raise RuntimeError("no state ends on our chain")
    state = states[0]
    every = sorted(r for r in rows if r[0] > state["height"])
    todo, before = every[:most], len(every)
    result = dict(record["blocks"])
    versions = Counter(result["versions"])
    for node in nodes if todo else ():
        taken = 0
        with node.sock:
            try:
                while todo and (per_node is None or taken < per_node):
                    node.extend(120)
                    wave = [(h, bytes.fromhex(d)[::-1]) for h, d, _ in todo[:peer.PER_REQUEST]]
                    got = node.blocks([d for _, d in wave])
                    ready = []
                    for h, d in wave:
                        if d not in got:
                            break
                        ready.append((h, d, got[d]))
                    if not ready:
                        raise peer.Misbehaved("does not have the next block")
                    fine, error, state = compare(binary, state, ready)
                    for size, covered, found in fine:
                        height = todo.pop(0)[0]
                        before -= 1
                        taken += 1
                        # After a reorganization some heights come a second time.
                        if height > result["last"]:
                            result["last"] = height
                            result["checked"] += 1
                            result["covered"] += covered
                            result["bytes"] += size
                            result["transactions"] += found.total()
                            versions += found
                    if error:
                        raise peer.Misbehaved(error)
            except (OSError, peer.Misbehaved) as e:
                print("blocks, next node:", type(e).__name__, e if isinstance(e, peer.Misbehaved) else "", flush=True)
        if per_node:
            print(f"node {node.agent or 'unknown'}: {taken} blocks, now at {state['height']}", flush=True)
        if not todo:
            break
    result["versions"] = dict(sorted(versions.items()))
    result["added"] = result["checked"] - record["blocks"]["checked"]
    result["behind"] = before
    print(f"blocks: {result['added']} compared, {before} left")
    if state["height"] != states[0]["height"]:
        states.insert(0, state)
    return dict(blocks=result, states=states[:KEEP])
