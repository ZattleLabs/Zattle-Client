// One round of the keeper. For every coin of our curve it burns what the final Zcash blocks since the
// last round decided, then collects the trading fees, divides them by the coin's terms and buys coins
// back for the next burns. It keeps no database: what it did last is in the memos of its transactions.
import BN from 'bn.js'
import { ComputeBudgetProgram, PublicKey, SystemProgram, Transaction, TransactionInstruction } from '@solana/web3.js'
import { NATIVE_MINT, TOKEN_PROGRAM_ID, createAssociatedTokenAccountIdempotentInstruction, createBurnCheckedInstruction, getAssociatedTokenAddressSync } from '@solana/spl-token'
import { DAMM_V2_MIGRATION_FEE_ADDRESS, DynamicBondingCurveClient, SwapMode, deriveDammV2PoolAddress } from '@meteora-ag/dynamic-bonding-curve-sdk'
import { CpAmm, getUnClaimLpFee } from '@meteora-ag/cp-amm-sdk'
import { terms } from './rules.mjs'

export const MEMO = new PublicKey('MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr')
export const memo = (text, signer) => new TransactionInstruction({ programId: MEMO, keys: [{ pubkey: signer, isSigner: true, isWritable: false }], data: Buffer.from(text) })
/** Smaller fees wait, so that they are not spent on transactions. In lamports. */
export const LEAST = 5_000_000n
/** A quiet coin settles its burns together, about every six hours. Each block still counts, in order. */
export const QUIET = 864
const SLIPPAGE = 300, DECIMALS = 6, big = (n) => BigInt(n.toString()), bn = (n) => new BN(n.toString())
const own = (ix) => !ix.programId.equals(ComputeBudgetProgram.programId)

/** Listing all coins is the heaviest question we ask, and public nodes refuse it now and then. */
async function again(ask, tries = 5) {
  for (let i = 1; ; i++) {
    try { return await ask() } catch (e) { if (i === tries) throw e }
    await new Promise((r) => setTimeout(r, 1500 * i))
  }
}

/** Sends a transaction again and again until it is confirmed or can no longer land. */
export async function land(connection, tx, ...signers) {
  const { blockhash, lastValidBlockHeight } = await connection.getLatestBlockhash('confirmed')
  Object.assign(tx, { recentBlockhash: blockhash, lastValidBlockHeight, feePayer: signers[0].publicKey })
  tx.sign(...signers)
  const raw = tx.serialize(), id = await connection.sendRawTransaction(raw, { preflightCommitment: 'confirmed' })
  for (;;) {
    const { value: [s] } = await connection.getSignatureStatuses([id])
    if (s?.err) throw new Error(`${id} failed: ${JSON.stringify(s.err)}`)
    if (s && s.confirmationStatus !== 'processed') return id
    if (await connection.getBlockHeight('confirmed') > lastValidBlockHeight) throw new Error(`${id} did not land`)
    await new Promise((r) => setTimeout(r, 1000))
    await connection.sendRawTransaction(raw, { skipPreflight: true }).catch(() => {})
  }
}

export class Keeper {
  /** `reserve` is the wallet that holds the reserve share. `known` remembers terms between rounds. */
  constructor({ connection, key, config, reserve, rule, known = {}, least = LEAST, quiet = QUIET, log = console.log }) {
    Object.assign(this, { connection, key, config, reserve, rule, known, least, quiet, log })
    this.dbc = new DynamicBondingCurveClient(connection, 'confirmed')
    this.amm = new CpAmm(connection)
  }

  async round(blocks) {
    const done = []
    for (const { publicKey, account } of await again(() => this.dbc.state.getPoolsByConfig(this.config))) {
      // One coin that fails must not hold up the others.
      try { done.push(await this.coin(publicKey, account, blocks)) } catch (e) {
        this.log(`${publicKey}: ${e.message}`)
        done.push({ pool: publicKey.toBase58(), error: e.message })
      }
    }
    return done
  }

  async coin(pool, account, blocks) {
    const state = account.poolState, mint = state.baseMint, first = blocks[0][0]
    const vault = getAssociatedTokenAddressSync(mint, this.key.publicKey)
    const result = { pool: pool.toBase58(), mint: mint.toBase58() }
    // First the burn, with the coins that were in the vault while these blocks were found.
    let { height: last, owed } = await this.last(vault)
    // An older list than last time must never let a block have a second turn.
    const tip = Math.max(blocks.at(-1)[0], last ?? 0), left = last === null ? 0n : await this.held(vault)
    // After an outage longer than our list, the blocks before it lose their turn. The note says which ones count.
    if (last !== null && last < first - 1) last = first - 1
    // Whatever is bought next must not burn for blocks before it, so a purchase settles them first.
    const early = await this.early(pool, account), open = state.isMigrated ? await this.open(mint) : null
    const buys = owed > 0n || (early.fees >= this.least && (open ?? early).trades) || open?.fees >= this.least
    if (left > 0n && last < tip && (buys || tip - last >= this.quiet)) {
      const after = this.rule.beats(last, left, blocks)
      if (after.burned > 0n) {
        result.burned = after.burned
        result.burn = await this.send([
          createBurnCheckedInstruction(vault, mint, this.key.publicKey, after.burned, DECIMALS),
          memo(`zattle burn blocks=${last + 1}-${after.height} hash=${blocks.at(-1)[1]} owed=${owed}`, this.key.publicKey),
        ])
      }
    }
    // Then the fees.
    if (!open) await this.spend(early, early, state, vault, tip, result)
    else {
      // Fees that were left on the curve buy coins in the open pool. Both do not fit into one transaction,
      // so the first one leaves a note of what is owed, and a later round finds it if this one breaks off.
      owed = (await this.spend(early, null, state, vault, tip, result)) ?? owed
      if (owed > 0n) result.buy = await this.send([...(await open.buy(owed)), memo(`zattle bought=${owed} block=${tip} owed=0`, this.key.publicKey)])
      await this.spend(open, open, state, vault, tip, result)
    }
    return result
  }

  /** Divides the fees of one market. Without a second one to buy in, it returns what is owed to the burn. */
  async spend(from, market, state, vault, tip, result) {
    const { fees } = from, { baseMint: mint } = state, pool = new PublicKey(result.pool)
    if (fees < this.least || (market && !market.trades)) return
    const t = await this.terms(pool)
    let [back, reserve, maker] = this.rule.divide(fees, t)
    // A payment that would leave an account below its rent is refused by Solana. It is burned instead.
    const rent = await this.connection.getMinimumBalanceForRentExemption(0), to = [[this.reserve, reserve], [state.creator, maker]], pay = []
    for (const [address, amount] of to) {
      if (!amount) continue
      if (BigInt(await this.connection.getBalance(address)) + amount < BigInt(rent)) back += amount
      else pay.push(SystemProgram.transfer({ fromPubkey: this.key.publicKey, toPubkey: address, lamports: amount }))
    }
    // All of it or nothing: claim, pay, buy and the note belong to one transaction.
    const owed = market ? 0n : back
    result.fees = (result.fees ?? 0n) + fees
    result.buy = await this.send([
      ...(await from.claim()), ...pay,
      createAssociatedTokenAccountIdempotentInstruction(this.key.publicKey, vault, this.key.publicKey, mint),
      ...(market ? await market.buy(back) : []),
      memo(`zattle fees=${fees} back=${back} reserve=${reserve} maker=${maker} block=${tip} owed=${owed}`, this.key.publicKey),
    ])
    return owed
  }

  /** The market of a coin that is still on the curve. */
  async early(pool, account) {
    const config = await this.dbc.state.getPoolConfig(this.config), payer = this.key.publicKey, state = account.poolState
    const fees = big(state.partnerQuoteFee)
    return {
      fees,
      // Between the end of the curve and the open pool nobody can.
      trades: state.quoteReserve.lt(config.migrationQuoteThreshold),
      claim: async () => (await this.dbc.partner.claimPartnerTradingFee({ feeClaimer: payer, payer, pool, maxBaseAmount: new BN(0), maxQuoteAmount: bn(fees) })).instructions,
      buy: async (amount) => {
        const quote = this.dbc.pool.swapQuote2({ virtualPool: account, config, swapBaseForQuote: false, currentPoint: new BN(await this.now()), slippageBps: SLIPPAGE, swapMode: SwapMode.PartialFill, amountIn: bn(amount) })
        return (await this.dbc.pool.swap2({ owner: payer, pool, swapBaseForQuote: false, referralTokenAccount: null, swapMode: SwapMode.PartialFill, amountIn: bn(amount), minimumAmountOut: quote.minimumAmountOut })).instructions
      },
    }
  }

  /** The market of a coin whose curve is complete. */
  async open(mint) {
    const owner = this.key.publicKey, option = (await this.dbc.state.getPoolConfig(this.config)).migrationFeeOption
    const pool = deriveDammV2PoolAddress(DAMM_V2_MIGRATION_FEE_ADDRESS[option], mint, NATIVE_MINT)
    const [mine] = await this.amm.getUserPositionByPool(pool, owner)
    if (!mine) throw new Error('no position in the open pool')
    const state = await this.amm.fetchPoolState(pool), fees = big(getUnClaimLpFee(state, mine.positionState).feeTokenB)
    const both = { pool, tokenAMint: state.tokenAMint, tokenBMint: state.tokenBMint, tokenAVault: state.tokenAVault, tokenBVault: state.tokenBVault, tokenAProgram: TOKEN_PROGRAM_ID, tokenBProgram: TOKEN_PROGRAM_ID }
    return {
      fees,
      trades: true,
      claim: async () => (await this.amm.claimPositionFee({ owner, position: mine.position, positionNftAccount: mine.positionNftAccount, ...both })).instructions,
      buy: async (amount) => {
        const quote = this.amm.getQuote({ inAmount: bn(amount), inputTokenMint: NATIVE_MINT, slippage: SLIPPAGE / 100, poolState: state, currentTime: await this.now(), currentSlot: await this.connection.getSlot(), tokenADecimal: DECIMALS, tokenBDecimal: 9 })
        return (await this.amm.swap({ payer: owner, inputTokenMint: NATIVE_MINT, outputTokenMint: mint, amountIn: bn(amount), minimumAmountOut: quote.minSwapOutAmount, referralTokenAccount: null, ...both })).instructions
      },
    }
  }

  /** The Zcash block up to which the vault is settled, from our newest note. Its height is null before the first buy. */
  async last(vault) {
    let before
    for (;;) {
      const page = await this.connection.getSignaturesForAddress(vault, { before, limit: 1000 }, 'confirmed')
      for (const s of page) {
        const m = !s.err && /zattle (?:burn blocks=\d+-|(?:fees|bought)=.* block=)(\d+).* owed=(\d+)/.exec(s.memo ?? '')
        // Anyone can write such a memo. Only ours count.
        if (m && (await this.payer(s.signature))?.equals(this.key.publicKey)) return { height: Number(m[1]), owed: BigInt(m[2]) }
      }
      if (page.length < 1000) return { height: null, owed: 0n }
      before = page.at(-1).signature
    }
  }

  async payer(signature) {
    const t = await this.connection.getTransaction(signature, { commitment: 'confirmed', maxSupportedTransactionVersion: 0 })
    return t?.transaction.message.staticAccountKeys[0]
  }

  /** The terms are in the memo of the transaction that made the pool, its very first one. */
  async terms(pool) {
    const id = pool.toBase58()
    if (this.known[id]) return this.known[id]
    let before, first
    for (;;) {
      const page = await this.connection.getSignaturesForAddress(pool, { before, limit: 1000 }, 'confirmed')
      first = page.at(-1) ?? first
      if (page.length < 1000) break
      before = first.signature
    }
    if (!first) throw new Error('no history yet')
    return (this.known[id] = terms(first.memo, this.rule))
  }

  async held(account) {
    const info = await this.connection.getTokenAccountBalance(account, 'confirmed').catch(() => null)
    return info ? BigInt(info.value.amount) : 0n
  }

  async now() { return (await this.connection.getBlockTime(await this.connection.getSlot())) ?? Math.floor(Date.now() / 1000) }

  async send(instructions) {
    const tx = new Transaction().add(ComputeBudgetProgram.setComputeUnitLimit({ units: 600_000 }), ComputeBudgetProgram.setComputeUnitPrice({ microLamports: 20_000 }), ...instructions.filter(own))
    return land(this.connection, tx, this.key)
  }
}
