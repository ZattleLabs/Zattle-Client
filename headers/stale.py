"""Records a reorganization from public nodes: the headers before it and both branches.

    python3 headers/stale.py <output.hex> <hash before the first header> <losing hash>

A node keeps a block that lost a race for a short while only, so this works within hours.
In our runs Zakura nodes sent such blocks and Zebra nodes did not.
Output, one header per line: 113 ancestors, the losing header, then the winning branch. Three nodes
have to send the same bytes. chain/ decides whether the headers are valid.
"""
from pathlib import Path
import random
import sys

import follow
import peer

ANCESTORS = 113  # what the difficulty rule needs
AFTER = 5        # headers of the winning branch
AGREE = 3


def record(node, before, losing):
    """The lines of the output as this node tells it, or None if it cannot."""
    block = node.blocks([losing]).get(losing)
    if block is None:
        return None
    chain = node.fetch([before], ANCESTORS + AFTER)[:ANCESTORS + AFTER]
    if len(chain) < ANCESTORS + AFTER or chain[0][4:36] != before:
        return None
    losing = block[:peer.HEADER]
    if losing[4:36] != peer.digest(chain[ANCESTORS - 1]) or losing == chain[ANCESTORS]:
        return None
    return (*chain[:ANCESTORS], losing, *chain[ANCESTORS:])


def collect(addresses, connect, before, losing):
    """Stops at the first version that enough nodes agree on."""
    votes = {}
    for address in addresses:
        try:
            node = connect(address)
        except (OSError, peer.Misbehaved):
            continue
        try:
            lines = record(node, before, losing)
        except (OSError, peer.Misbehaved):
            continue
        finally:
            node.sock.close()
        print(f"node {node.agent or 'unknown'}: {'both branches' if lines else 'nothing usable'}", flush=True)
        if lines:
            votes[lines] = votes.get(lines, 0) + 1
            if votes[lines] == AGREE:
                return lines
    raise SystemExit("not enough nodes agree")


if __name__ == "__main__":
    output, before, losing = sys.argv[1:]
    lines = collect(follow.addresses(random.SystemRandom()), peer.connect,
                    *(bytes.fromhex(h)[::-1] for h in (before, losing)))
    Path(output).write_text("".join(h.hex() + "\n" for h in lines))
