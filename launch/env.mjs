import { Connection, Keypair, PublicKey } from '@solana/web3.js'
import bs58 from 'bs58'

const MAINNET = '5eykt4UsFv8P8NJdTREpY1vzqKqZKvdpKuc147dw2N9d'
/** The network has to be the one that the operator named, so that nothing reaches mainnet by accident. */
export async function connect() {
  const connection = new Connection(process.env.SOLANA_RPC || 'https://api.mainnet-beta.solana.com', 'confirmed')
  const main = await connection.getGenesisHash() === MAINNET, network = process.env.LAUNCH_NETWORK
  if (network !== (main ? 'mainnet' : 'test')) throw new Error(`LAUNCH_NETWORK is ${network || 'not set'}, but this is ${main ? 'mainnet' : 'a test network'}`)
  return connection
}
/** From the environment only, as a wallet exports it. It is never printed. */
export function wallet() {
  const text = (process.env.KEEPER_KEY ?? '').trim()
  try { return Keypair.fromSecretKey(text.startsWith('[') ? Uint8Array.from(JSON.parse(text)) : bs58.decode(text)) } catch { throw new Error('KEEPER_KEY is missing or not a Solana key') }
}
