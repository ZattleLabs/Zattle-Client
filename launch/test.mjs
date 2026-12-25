// Runs a launch, trades, the keeper and the move to an open pool on a local copy of Solana mainnet, with
// the real Meteora programs. Nothing leaves this machine except reads. Needs `sh build.sh` once.
import test, { after, before } from 'node:test'
import assert from 'node:assert/strict'
import BN from 'bn.js'
import { ComputeBudgetProgram, Connection, Keypair, LAMPORTS_PER_SOL as SOL, SystemProgram, Transaction } from '@solana/web3.js'
import { NATIVE_MINT, getAssociatedTokenAddressSync } from '@solana/spl-token'
import { Surfnet } from '@solana/surfpool'
import { DAMM_V2_MIGRATION_FEE_ADDRESS, DynamicBondingCurveClient, SwapMode, deriveDammV2PoolAddress, deriveDbcPoolAddress } from '@meteora-ag/dynamic-bonding-curve-sdk'
import { CpAmm } from '@meteora-ag/cp-amm-sdk'
import { RAISE, curve } from './curve.mjs'
import { DEFAULT, final, rules, terms, written } from './rules.mjs'
import { Keeper, land, memo } from './keeper.mjs'

const dir = new URL('rules/', import.meta.url).pathname
const rule = rules(dir + 'heartbeat.wasm', dir + 'gates.wasm')
const chain = (from, to) => Array.from({ length: to - from + 1 }, (_, i) => [from + i, ((from + i) * 7919 % 256).toString(16).padStart(64, '0')])

test('terms are read back, and bad ones become a full burn', () => {
  const t = { burn: 5000, reserve: 4000, maker: 1000 }
  assert.deepEqual(terms('[52] ' + written(t), rule), t)
  for (const bad of [null, 'hello', written({ burn: 1000, reserve: 8000, maker: 1000 }), written({ burn: 5000, reserve: 2000, maker: 3000 }), written({ burn: 5000, reserve: 5000, maker: 5000 }), 'zattle launch burn=5000 reserve=4000 maker=10001']) assert.equal(terms(bad, rule), DEFAULT)
})
test('blocks have to be complete and in order', () => {
  const text = chain(1, 10).reverse().map(([h, x]) => `${h} ${x} 0`).join('\n')
  assert.deepEqual(final(text, 4).map(([h]) => h), [1, 2, 3, 4, 5, 6])
  assert.throws(() => final(text.replace(/^7 .*\n/m, ''), 4))
  assert.throws(() => rule.beats(1, 1000n, chain(5, 9)), /missing/)
})

// The test node leaves one number of an epoch empty that web3.js insists on.
const local = (url) => new Connection(url, { commitment: 'confirmed', fetch: async (...a) => new Response((await (await fetch(...a)).text()).replace('"transactionCount":null', '"transactionCount":0')) })
let net, connection
before(() => { net = Surfnet.startWithConfig({ offline: false, remoteRpcUrl: process.env.SOLANA_RPC || 'https://api.mainnet-beta.solana.com' }); connection = local(net.rpcUrl) })
after(() => net?.stop())

test('from launch to open pool', { timeout: 300_000 }, async (t) => {
  const [key, maker, trader, reserve, config, mint] = Array.from({ length: 6 }, () => Keypair.generate())
  for (const [k, n] of [[key, 1], [maker, 1], [trader, 400], [reserve, 1]]) net.fundSol(k.publicKey.toBase58(), n * SOL)
  const dbc = new DynamicBondingCurveClient(connection, 'confirmed'), amm = new CpAmm(connection)
  const send = (tx, ...signers) => land(connection, new Transaction().add(ComputeBudgetProgram.setComputeUnitLimit({ units: 800_000 }), ...tx.instructions.filter((i) => !i.programId.equals(ComputeBudgetProgram.programId))), ...signers)
  const sol = async (k) => BigInt(await connection.getBalance(k.publicKey)), supply = async () => BigInt((await connection.getTokenSupply(mint.publicKey)).value.amount)
  const pool = deriveDbcPoolAddress(NATIVE_MINT, mint.publicKey, config.publicKey), vault = getAssociatedTokenAddressSync(mint.publicKey, key.publicKey)
  const buy = async (n) => send(await dbc.pool.swap2({ owner: trader.publicKey, pool, swapBaseForQuote: false, referralTokenAccount: null, swapMode: SwapMode.PartialFill, amountIn: new BN(n * SOL), minimumAmountOut: new BN(0) }), trader)
  const keeper = new Keeper({ connection, key, config: config.publicKey, reserve: reserve.publicKey, rule, least: 50_000_000n, quiet: 1, log: () => {} })
  const round = async (blocks) => { const [r, ...more] = await keeper.round(blocks); assert.equal(more.length, 0); assert.equal(r.error, undefined, r.error); return r }

  await t.test('the curve is accepted', async () => { await send(await dbc.partner.createConfig2({ ...curve(), config: config.publicKey, feeClaimer: key.publicKey, leftoverReceiver: key.publicKey, quoteMint: NATIVE_MINT, payer: key.publicKey }), key, config) })
  await t.test('a visitor launches with their own wallet', async () => {
    const tx = await dbc.creator.createPool({ name: 'Night Owl', symbol: 'OWL', uri: 'https://example.com/owl.json', payer: maker.publicKey, poolCreator: maker.publicKey, config: config.publicKey, baseMint: mint.publicKey })
    await send(new Transaction().add(...tx.instructions, memo(written({ burn: 5000, reserve: 4000, maker: 1000 }), maker.publicKey)), maker, mint)
    assert.equal(await supply(), 10n ** 15n)
    const info = (await connection.getParsedAccountInfo(mint.publicKey)).value.data.parsed.info
    assert.equal(info.mintAuthority, null); assert.equal(info.freezeAuthority, null)
  })
  await t.test('small fees wait', async () => { await buy(1); const r = await round(chain(90, 100)); assert.equal(r.buy, undefined) })
  await t.test('fees are divided by the terms and buy coins back', async () => {
    await buy(19)
    const a = await sol(reserve), b = await sol(maker), r = await round(chain(90, 100))
    // 20 SOL of trades leave 1% in fees, and 80% of that is ours.
    assert.equal(r.fees, 160_000_000n)
    assert.equal(await sol(reserve) - a, 64_000_000n); assert.equal(await sol(maker) - b, 16_000_000n)
    assert.ok(await keeper.held(vault) > 0n); assert.equal(r.burned, undefined)
  })
  await t.test('blocks burn exactly what the rule says, once', async () => {
    const held = await keeper.held(vault), all = await supply(), want = rule.beats(100, held, chain(101, 150)).burned
    const r = await round(chain(90, 150))
    assert.equal(r.burned, want); assert.equal(all - await supply(), want); assert.equal(await keeper.held(vault), held - want)
    assert.equal((await round(chain(90, 150))).burned, undefined)
  })
  await t.test('a quiet coin settles many blocks at once', async () => {
    const held = await keeper.held(vault); keeper.quiet = 10
    assert.equal((await round(chain(90, 155))).burned, undefined)
    assert.equal((await round(chain(90, 160))).burned, rule.beats(150, held, chain(151, 160)).burned); keeper.quiet = 1
  })
  await t.test('a memo from someone else changes nothing', async () => {
    const touch = SystemProgram.transfer({ fromPubkey: trader.publicKey, toPubkey: vault, lamports: 1 })
    await send(new Transaction().add(touch, memo('zattle burn blocks=1-9999999 hash=0 owed=5', trader.publicKey)), trader)
    assert.deepEqual(await keeper.last(vault), { height: 160, owed: 0n })
  })
  await t.test('an old list of blocks burns nothing', async () => { assert.equal((await round(chain(90, 120))).burned, undefined) })
  await t.test('the full curve moves to an open pool that nobody can empty', async () => {
    await buy(100)
    const v = (await dbc.state.getPool(pool)).poolState
    assert.ok(v.quoteReserve.gte(new BN(RAISE * SOL)))
    assert.equal((await round(chain(90, 161))).buy, undefined)
    const option = (await dbc.state.getPoolConfig(config.publicKey)).migrationFeeOption, damm = DAMM_V2_MIGRATION_FEE_ADDRESS[option]
    const m = await dbc.migration.migrateToDammV2({ payer: trader.publicKey, virtualPool: pool, pool, dammConfig: damm })
    await send(m.transaction, trader, m.firstPositionNftKeypair, m.secondPositionNftKeypair)
    const [mine] = await amm.getUserPositionByPool(deriveDammV2PoolAddress(damm, mint.publicKey, NATIVE_MINT), key.publicKey)
    assert.ok(mine.positionState.permanentLockedLiquidity.gtn(0)); assert.ok(mine.positionState.unlockedLiquidity.isZero()); assert.ok(mine.positionState.vestedLiquidity.isZero())
  })
  await t.test('the keeper goes on in the open pool', async () => {
    // The last buys on the curve left fees that nobody could spend there.
    // The first try breaks off between claiming and buying. The next round makes up for it, once.
    const { send: real } = keeper; let count = 0
    keeper.send = function (...a) { if (++count === 3) throw new Error('lost'); return real.apply(this, a) }
    const before = await keeper.held(vault), [broken] = await keeper.round(chain(90, 162)); keeper.send = real
    assert.equal(broken.error, 'lost')
    const { owed } = await keeper.last(vault), kept = await sol(key); assert.ok(owed > 250_000_000n, `${owed}`); assert.ok(await keeper.held(vault) < before)
    const rest = await round(chain(90, 162)), paid = kept - await sol(key); assert.ok(paid >= owed && paid < owed + 100_000n, `${paid}`)
    assert.ok(await keeper.held(vault) > before); assert.ok(rest.buy); assert.equal((await round(chain(90, 162))).buy, undefined)
    assert.ok((await dbc.state.getPool(pool)).poolState.partnerQuoteFee.isZero())
    const damm = deriveDammV2PoolAddress(DAMM_V2_MIGRATION_FEE_ADDRESS[(await dbc.state.getPoolConfig(config.publicKey)).migrationFeeOption], mint.publicKey, NATIVE_MINT), s = await amm.fetchPoolState(damm)
    await send(await amm.swap({ payer: trader.publicKey, pool: damm, inputTokenMint: NATIVE_MINT, outputTokenMint: mint.publicKey, amountIn: new BN(20 * SOL), minimumAmountOut: new BN(0), tokenAMint: s.tokenAMint, tokenBMint: s.tokenBMint, tokenAVault: s.tokenAVault, tokenBVault: s.tokenBVault, tokenAProgram: (await connection.getAccountInfo(s.tokenAMint)).owner, tokenBProgram: (await connection.getAccountInfo(s.tokenBMint)).owner, referralTokenAccount: null }), trader)
    const held = await keeper.held(vault), a = await sol(reserve), r = await round(chain(90, 170))
    assert.ok(r.fees >= 150_000_000n && r.fees <= 163_000_000n, `${r.fees}`); assert.equal(await sol(reserve) - a, r.fees * 4n / 10n)
    assert.equal(r.burned, rule.beats(162, held, chain(163, 170)).burned)
    assert.ok(await keeper.held(vault) > held)
  })
  await t.test('after a long outage only blocks of the list count', async () => {
    const held = await keeper.held(vault), r = await round(chain(200, 210))
    assert.equal(r.burned, rule.beats(199, held, chain(200, 210)).burned); assert.equal((await keeper.last(vault)).height, 210)
  })
})
