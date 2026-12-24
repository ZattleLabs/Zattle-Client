"""Builds the record that headers/bodies.py goes on from, once per network upgrade.

    python3 headers/catchup.py <zattle-blocks binary> <record.json>

The headers come from a node too. Compares every block from the activation of NU8 to the last committed header. The commitment trees
right before NU8 come from a public server (fixtures/nu8-start.json). They need no trust, see
blocks/src/commitment.rs.
"""
import json
from pathlib import Path
import random
import sys

import bodies
import follow
import history
import peer

ROOT = Path(__file__).resolve().parent.parent
START = ROOT / "fixtures" / "nu8-start.json"
PER_NODE = 4_000   # blocks, then another node takes over


def rows(start, ask, addresses, known):
    """Heights and hashes between the start and the committed headers. Every header names its
    parent, and the chain has to end at the first committed one, so no node can slip in others."""
    count = follow.FIRST - start["height"] - 1
    for address in addresses:
        try:
            got, node = ask(address, [bytes.fromhex(start["hash"])[::-1]], count)
        except (OSError, peer.Misbehaved):
            continue
        node.sock.close()
        chain = got[:count] + known
        links = [bytes.fromhex(start["hash"])[::-1]] + [peer.digest(h) for h in chain]
        if len(chain) == count + len(known) and all(h[4:36] == links[i] for i, h in enumerate(chain)):
            return [(start["height"] + i, d[::-1].hex(), 0) for i, d in enumerate(links)]
        print("headers of this node do not reach the committed ones", flush=True)
    raise SystemExit("No node had the headers.")


def main(binary, out):
    start = json.loads(START.read_text())
    empty = dict(first=start["height"] + 1, last=start["height"], checked=0, covered=0, skipped=0, transactions=0, bytes=0,
                 versions={})
    known = [bytes.fromhex(x) for x in follow.FIXTURE.read_text().split()]
    rng = random.SystemRandom()
    chain = rows(start, peer.ask, history.addresses(rng), known)
    print("headers linked from", chain[0][0], "to", chain[-1][0], chain[-1][1], flush=True)
    record = bodies.follow(binary, dict(blocks=empty, states=[start]), chain,
                           bodies.lines([], history.addresses(rng), peer.connect), most=len(chain), per_node=PER_NODE)
    record["states"] = record["states"][:1]
    Path(out).write_text(json.dumps(record, indent=1) + "\n")
    print(json.dumps(record["blocks"]))
    if record["blocks"]["behind"]:
        sys.exit("Not all blocks were compared.")


if __name__ == "__main__":
    main(*sys.argv[1:])
