import { useEffect } from 'react'
import { Connection, Keypair } from '@solana/web3.js'
import { useConnection, useWallet } from '@solana/wallet-adapter-react'
import { useMagicblockStore } from './store'

export function useMagicblockInitialize() {
  const { connection } = useConnection()
  const { publicKey, sendTransaction } = useWallet()

  const ephemeralUrl = useMagicblockStore((s) => s.ephemeralUrl)
  const setConnections = useMagicblockStore((s) => s.setConnections)
  const setWallet = useMagicblockStore((s) => s.setWallet)
  const setTempKeypair = useMagicblockStore((s) => s.setTempKeypair)
  const setEphemeralConnected = useMagicblockStore((s) => s.setEphemeralConnected)
  const setError = useMagicblockStore((s) => s.setError)

  useEffect(() => {
    if (!connection) return

    const ephemeral = new Connection(ephemeralUrl)
    setConnections(connection, ephemeral)

    let cancelled = false
    ;(async () => {
      try {
        // Quick ping to validate the WS endpoint works.
        await ephemeral.getSlot()
        if (!cancelled) setEphemeralConnected(true)
      } catch (err: any) {
        console.warn('[magicblock] ephemeral connection failed', err)
        if (!cancelled) {
          setEphemeralConnected(false)
          setError(err?.message || 'Failed to connect to ephemeral rollup')
        }
      }
    })()

    return () => {
      cancelled = true
    }
  }, [connection, ephemeralUrl, setConnections, setEphemeralConnected, setError])

  useEffect(() => {
    if (!publicKey) {
      setWallet(null, sendTransaction)
      setTempKeypair(null)
      return
    }

    setWallet(publicKey.toBase58(), sendTransaction)

    // Deterministic temp keypair (MVP) so the user only funds it once.
    // Do NOT use this pattern for real security.
    try {
      const kp = Keypair.fromSeed(publicKey.toBytes())
      setTempKeypair(kp)
    } catch (err) {
      console.warn('[magicblock] temp keypair failed', err)
      setTempKeypair(null)
    }
  }, [publicKey, sendTransaction, setTempKeypair, setWallet])
}
