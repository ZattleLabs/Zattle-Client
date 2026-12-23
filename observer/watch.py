"""Public mainnet metadata sampler. No proof or parent checks."""
import datetime as dt
import json
import os
from pathlib import Path
import re
import sys
import time
from urllib.request import urlopen

URL = "https://api.blockchair.com/zcash/blocks?limit=100&s=id(desc)"


def update(old, rows, now):
    if not isinstance(rows, list) or not 1 <= len(rows) <= 100:
        raise ValueError("invalid window")
    fresh = {}
    for row in rows:
        h, digest, count = row["id"], row["hash"], row["transaction_count"]
        if (type(h) is not int or not 0 <= h < 2**32 or h in fresh
                or type(count) is not int or not 0 <= count < 2**32
                or not re.fullmatch("[0-9a-f]{64}", digest)):
            raise ValueError("invalid record")
        stamp = dt.datetime.strptime(row["time"], "%Y-%m-%d %H:%M:%S")
        fresh[h] = dict(height=h, hash=digest, transactions=count,
                        timestamp=int(stamp.replace(tzinfo=dt.timezone.utc).timestamp()))
    start, tip = min(fresh), max(fresh)
    if tip-start+1 != len(fresh):
        raise ValueError("incomplete window")
    previous = {b["height"]: b for b in old.get("blocks", [])}
    if previous and tip < max(previous):
        raise ValueError("provider behind checkpoint")
    overlap = previous.keys() & fresh.keys()
    changed = sorted(h for h in overlap if previous[h]["hash"] != fresh[h]["hash"])
    event = old.get("lastEvent")
    if changed:
        event = dict(kind="hash change", at=now, height=changed[0], count=len(changed))
    elif previous and not overlap:
        gap = start-max(previous)-1
        event = dict(kind="window gap" if gap else "no overlap", at=now,
                     height=max(previous)+1, count=gap)
    return dict(observed=now, source=URL, height=tip, lastEvent=event,
                added=len(fresh.keys()-previous.keys()), overlap=len(overlap),
                blocks=[fresh[h] for h in sorted(fresh, reverse=True)])


def poll(path):
    old = json.loads(path.read_text()) if path.exists() else {}
    for delay in (0, 3, 10):
        time.sleep(delay)
        try:
            with urlopen(URL, timeout=15) as r:
                rows = json.loads(r.read(2_000_000))["data"]
            state = update(old, rows, int(time.time()))
            break
        except (OSError, ValueError, KeyError, TypeError):
            if delay == 10:
                raise
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(state, indent=2)+"\n")
    os.replace(tmp, path)
    print("Observed", state["height"], "at", state["observed"], flush=True)


if __name__ == "__main__":
    path = Path("state.json")
    if sys.argv[1:] == ["--once"]:
        poll(path)
    else:
        while True:
            try:
                poll(path)
            except Exception as exc:
                print("Checkpoint unchanged:", type(exc).__name__, file=sys.stderr)
            time.sleep(120)
