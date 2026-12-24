# M3 · Mainnet headers from public nodes
headers/ connects the M3 chain state to the Zcash network. It opens outbound connections to public mainnet nodes, asks for block headers and closes them again. It accepts no connections, relays nothing and keeps no peers. It is not a node.

## How a run works
- Start with the 113 committed headers in fixtures/chain-recent.hex, or with the saved journal that grew from them
- Collect addresses from four public DNS seeds, shuffle them and keep one per /16 network
- Ask one node after the other for everything after a block ten below our tip, until three have answered. If the addresses run out, the seeds are asked again, up to four times and for at most five minutes
- Hand the raw headers to zattle-chain. It alone decides what is valid
- Ask the same nodes for the new blocks and compare every byte with the headers, see docs/blocks.md
- Compare the result with the hashes the M2 observer sampled from Blockchair
- Publish a summary without node addresses

headers/peer.py is the network part. It checks magic, checksum, length and count of each message, and that headers follow each other. Messages above 2 MiB, more than 160 headers and nodes older than NU7 end the conversation. Everything about proof of work, difficulty, time and forks stays in chain/.

A node that sends an invalid header changes nothing. Its valid headers before the first bad one are kept, because they were checked like any other.

## What the summary says
`headers` counts the best chain above the committed start. `nodes.agreed` counts nodes whose last header is part of our best chain. If `answered` is below `wanted`, the headers are checked as always, but fewer nodes confirmed that no better chain exists. Many public nodes hang up before saying anything, probably because they have no free slot. That is why `asked` is usually much larger than `answered`. `compared` holds the heights shared with the Blockchair sample and how many hashes differ. `reorgs` lists the last 20 changes of branch.

GitHub Actions requests a run every ten minutes. GitHub starts such runs late or skips them, so real pauses are longer. `runs` lists the actual times. Missed blocks are fetched in the next run.

## Limits
- Three answering nodes can all be wrong or belong to one operator. They cannot invent proof of work, but they can hide a better chain
- The start is taken as given in every run. docs/history.md shows that it follows from genesis
- No transaction is validated
- The journal is saved in the GitHub Actions cache. If it is lost, the next run starts again at the committed headers. Reorganizations seen before stay only in the published summary
- Every start replays the whole journal, about 5 MB per day. The committed start has to move forward from time to time

Run python3 -m unittest discover -s headers after building chain/ and blocks/. The tests use a local stand-in for the node and recorded headers. See verification/headers.log. Published summaries are on the chain-data branch.
