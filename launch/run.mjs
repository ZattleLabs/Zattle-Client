// One round of the keeper: node run.mjs <blocks from zattle-chain tail> <file for known terms>
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { PublicKey } from '@solana/web3.js'
import { final, rules } from './rules.mjs'
import { Keeper } from './keeper.mjs'
import { connect, wallet } from './env.mjs'

/** Zcash nodes never replace more than 99 blocks, so a block with 100 on top has its final hash. */
const DEPTH = 100
const [tail, terms] = process.argv.slice(2), dir = new URL('rules/', import.meta.url).pathname
const known = existsSync(terms) ? JSON.parse(readFileSync(terms, 'utf8')) : {}
const keeper = new Keeper({ connection: await connect(), key: wallet(), config: new PublicKey(process.env.LAUNCH_CONFIG), reserve: new PublicKey(process.env.LAUNCH_RESERVE), rule: rules(dir + 'heartbeat.wasm', dir + 'gates.wasm'), known })
const done = await keeper.round(final(readFileSync(tail, 'utf8'), DEPTH))
writeFileSync(terms, JSON.stringify(known))
for (const d of done) console.log(JSON.stringify(d, (_, v) => (typeof v === 'bigint' ? v.toString() : v)))
console.log(`${done.length} coins, ${done.filter((d) => d.error).length} failed`)
if (done.some((d) => d.error)) process.exitCode = 1
