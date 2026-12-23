# M2 · Public metadata observer
Run python3 -m unittest discover -s observer -v from the repository root.
Run python3 observer/watch.py --once for a single poll or omit the flag for a local loop with a 120-second pause. Each successful poll atomically replaces state.json. Use one writer per directory.

GitHub Actions requests a poll every ten minutes. GitHub starts such runs late or skips them, so real pauses are longer. Successful results are published to the observer-data branch. Failures leave the last good checkpoint in place. The website reads this branch separately from the interactive ten-block feed. Both use Blockchair. They share the same trust boundary.

The observer compares up to 100 public heights and hashes per window. It records the latest gap, lack of overlap or hash change. A changed hash could indicate a provider correction or reorganization. After an outage it fetches up to 900 missing heights plus the last ten known ones, so the new window meets the checkpoint and changed hashes stay visible. Fetched heights beyond the newest 100 are compared, not stored. Longer outages are recorded in `gaps`. `polls` lists the last 288 successful fetch times and shows how regular the schedule really is. A poll timestamp records the fetch time, never an assertion of freshness or synchronization. No parent, consensus, proof or transaction validation occurs.
