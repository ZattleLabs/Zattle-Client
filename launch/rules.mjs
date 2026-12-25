// The Rattle rules as WebAssembly, built from heartbeat/src/rule.rt and gates/src/launch.rt by
// scripts/heartbeat.sh and scripts/gates.sh. The keeper has no arithmetic of its own for shares and burns.
import { readFileSync } from 'node:fs'

const load = (path) => new WebAssembly.Instance(new WebAssembly.Module(readFileSync(path))).exports
/** The maker gets no coins and the liquidity never unlocks, so the lock of the terms is the longest there is. */
const FOREVER = 0xffffffff

export function rules(heartbeat, gates) {
  const h = load(heartbeat), g = load(gates)
  const out = (m, n) => [...new BigUint64Array(m.memory.buffer, m.out(), n)]
  return {
    /** [burn, reserve, maker] of the fees, or null if the rule refuses the terms. */
    divide(fees, t) {
      return g.launch(fees, BigInt(t.burn), BigInt(t.reserve), BigInt(t.maker), FOREVER) === 0 ? out(g, 3) : null
    },
    /** Lets every block have its turn. `blocks` is [height, hash] in order; blocks before `height` are passed over. */
    beats(height, left, blocks) {
      let burned = 0n
      for (const [next, hash] of blocks) {
        const answer = h.beat(height, left, burned, next, parseInt(hash.slice(-2), 16))
        if (answer === 1) continue
        if (answer === 2) throw new Error(`blocks between ${height} and ${next} are missing`)
        ;[left, burned] = out(h, 2)
        height = next
      }
      return { height, left, burned }
    },
  }
}

/** All fees feed the burn when a coin came without valid terms, for example past our website. */
export const DEFAULT = { burn: 10_000, reserve: 0, maker: 0 }
export const written = (t) => `zattle launch burn=${t.burn} reserve=${t.reserve} maker=${t.maker}`
export function terms(memo, rule) {
  const m = /zattle launch burn=(\d{1,5}) reserve=(\d{1,5}) maker=(\d{1,5})(?!\d)/.exec(memo ?? '')
  const t = m && { burn: +m[1], reserve: +m[2], maker: +m[3] }
  return t && rule.divide(1_000_000n, t) ? t : DEFAULT
}

/** Lines of `zattle-chain tail`, newest first, to final blocks in order. */
export function final(text, depth) {
  const rows = text.trim().split('\n').map((l) => l.split(' ')).map(([h, hash]) => [Number(h), hash])
  if (rows.some(([h, hash], i) => !Number.isInteger(h) || !/^[0-9a-f]{64}$/.test(hash) || (i && h !== rows[i - 1][0] - 1))) throw new Error('not a list of blocks')
  return rows.slice(depth).reverse()
}
