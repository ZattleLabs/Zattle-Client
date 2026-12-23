# M3 · Headers from genesis
The live check in docs/headers-live.md trusts a start at block 3,707,863. headers/history.py works on removing that trust. It asks public nodes for the headers since block 0 and checks each of them in order.

## How it works
Blocks far below the tip no longer change. There is no branch to choose, so zattle-chain walk goes in a straight line and keeps only the newest 113 headers and the total work. The state file has 168 KB, while all headers together would take about 5.5 GB. It is replaced as a whole after every 8,000 headers, so a stopped run goes on where it was.

Every header passes the same rules as in the live check: layout, version, target, hash, Equihash, parent, required difficulty and block time. The first block must be mainnet genesis.

fixtures/checkpoints.txt holds 708 heights and hashes taken from Zebra's mainnet checkpoint list (MIT or Apache-2.0), at least 5,000 blocks apart, up to block 3,662,587. A different block at one of these heights is refused. Without this a node could send a valid but cheap branch from the early years. The checkpoints replace no check.

## Result so far
A run on GitHub Actions checked blocks 1 to 100,000 in 75 seconds: 56 waiting for one node, 5 checking, the rest for finding one. verification/history.log has the output. The last hash is the one Blockchair shows.

The full distance to block 3,707,863 has not been walked. If it is, the last hash has to equal the start of the live check.

## Limits
- One straight line. If a node sends a branch, the walk cannot step back. It stops, and the state has to be deleted
- The state is trusted when a run goes on. Only its last 113 headers are checked again
- Headers only. No transactions, commitments or block bodies

Start it by hand with the workflow "Header history from genesis", or locally with python3 headers/history.py, the built program, a state path and a target height.
