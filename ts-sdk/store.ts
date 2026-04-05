import { create } from 'zustand'
import {
  LAMPORTS_PER_SOL,
  PublicKey,
  SystemProgram,
  Transaction,
  type Connection,
  type Keypair,
} from '@solana/web3.js'

export type MagicblockStatus = 'disconnected' | 'connecting' | 'connected'

type MagicblockState = {
  status: MagicblockStatus
  error: string | null

  rpcEndpoint: string
  ephemeralUrl: string
  baseConnection: Connection | null
  ephemeralConnection: Connection | null

  wallet: string | null
  sendTransaction: any
  tempKeypair: Keypair | null

  isEphemeralConnected: boolean

  setRpcEndpoint: (endpoint: string) => void
  setEphemeralUrl: (url: string) => void
  setConnections: (base: Connection, ephemeral: Connection) => void
  setWallet: (wallet: string | null, sendTransaction: any) => void
  setTempKeypair: (kp: Keypair | null) => void
  setEphemeralConnected: (connected: boolean) => void
  setError: (error: string | null) => void

  fundTempKeypair: (amountSol?: number) => Promise<string | null>
}

export const useMagicblockStore = create<MagicblockState>((set) => ({
  status: 'disconnected',
  error: null,

  rpcEndpoint: 'https://rpc.magicblock.app/devnet',
  ephemeralUrl: 'https://devnet-as.magicblock.app',
  baseConnection: null,
  ephemeralConnection: null,

  wallet: null,
  sendTransaction: null,
  tempKeypair: null,

  isEphemeralConnected: false,

  setRpcEndpoint: (rpcEndpoint) => set({ rpcEndpoint }),
  setEphemeralUrl: (ephemeralUrl) => set({ ephemeralUrl }),
  setConnections: (baseConnection, ephemeralConnection) =>
    set({ baseConnection, ephemeralConnection }),
  setWallet: (wallet, sendTransaction) => set({ wallet, sendTransaction }),
  setTempKeypair: (tempKeypair) => set({ tempKeypair }),
  setEphemeralConnected: (isEphemeralConnected) => set({ isEphemeralConnected }),
  setError: (error) => set({ error }),

  fundTempKeypair: async (amountSol = 0.05) => {
    const state = useMagicblockStore.getState()
    const { baseConnection, wallet, sendTransaction, tempKeypair } = state
    if (!baseConnection || !wallet || !sendTransaction || !tempKeypair) {
      set({ error: 'Wallet/base connection not ready' })
      return null
    }

    try {
      set({ error: null })
      const from = new PublicKey(wallet)
      const lamports = Math.max(0, amountSol) * LAMPORTS_PER_SOL
      const tx = new Transaction().add(
        SystemProgram.transfer({
          fromPubkey: from,
          toPubkey: tempKeypair.publicKey,
          lamports,
        })
      )

      const sig = await sendTransaction(tx, baseConnection)
      await baseConnection.confirmTransaction(sig, 'confirmed')
      return sig
    } catch (err: any) {
      console.warn('[magicblock] fund temp failed', err)
      set({ error: err?.message || 'Failed to fund temp keypair' })
      return null
    }
  },
}))
