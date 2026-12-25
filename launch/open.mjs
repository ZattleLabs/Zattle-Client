// Creates the one curve on Solana that every launch uses. It costs about 0.01 SOL of rent and cannot be
// changed afterwards. The keeper's wallet pays and is the only one that can collect the fees.
import { Keypair, LAMPORTS_PER_SOL } from '@solana/web3.js'
import { NATIVE_MINT } from '@solana/spl-token'
import { DynamicBondingCurveClient } from '@meteora-ag/dynamic-bonding-curve-sdk'
import { RAISE, curve } from './curve.mjs'
import { connect, wallet } from './env.mjs'
import { land } from './keeper.mjs'

const connection = await connect(), key = wallet(), config = Keypair.generate()
const before = await connection.getBalance(key.publicKey)
console.log(`keeper ${key.publicKey} holds ${before / LAMPORTS_PER_SOL} SOL`)
const tx = await new DynamicBondingCurveClient(connection, 'confirmed').partner.createConfig2({ ...curve(), config: config.publicKey, feeClaimer: key.publicKey, leftoverReceiver: key.publicKey, quoteMint: NATIVE_MINT, payer: key.publicKey })
const id = await land(connection, tx, key, config)
console.log(`curve ${config.publicKey}\ntransaction ${id}\nopens a pool at ${RAISE} SOL\ncost ${(before - await connection.getBalance(key.publicKey)) / LAMPORTS_PER_SOL} SOL`)
