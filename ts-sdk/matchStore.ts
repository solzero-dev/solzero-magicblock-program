import { create } from 'zustand'
import * as anchor from '@coral-xyz/anchor'
import { PublicKey, SystemProgram, type Connection, type Transaction } from '@solana/web3.js'
import type { PlayerNetState, SkillEvent, SkillKind } from '@/platform/multiplayer/types'
import { CAPS_WARS_IDL } from './idl'
import { useMagicblockStore } from './store'

type MagicblockMatchStatus = 'disconnected' | 'connecting' | 'connected'

type MagicblockMatchState = {
  status: MagicblockMatchStatus
  error: string | null

  roomId: string | null
  programId: string
  matchStatePda: string | null
  matchStreamPda: string | null
  streamExists: boolean
  matchStateOwner: string | null
  matchStreamOwner: string | null
  matchStateDelegated: boolean
  matchStreamDelegated: boolean
  subscriptionId: number | null
  subscriptionKind: 'base' | 'ephemeral' | null
  subscriptionMode: 'ws' | 'poll' | null
  pollIntervalId: number | null
  pollLastAt: number | null
  pollLastFound: boolean
  pollLastError: string | null
  lastSeqByStream: Record<string, bigint>

  events: MagicblockNetEvent[]

  players: Record<string, PlayerNetState>
  skillEvents: SkillEvent[]
  lastSkillByPlayer: Record<string, SkillEvent | undefined>
  lastSend:
    | null
    | {
        t: number
        kind: 'player:update' | 'skill' | 'init' | 'delegate' | 'undelegate'
        via: 'base' | 'er'
        roomId: string
        sig: string
      }

  ensureProgram: () => anchor.Program | null
  derivePdas: (roomId: string) => { matchState: PublicKey; matchStream: PublicKey } | null
  join: (roomId: string) => Promise<void>
  leave: () => Promise<void>

  refreshDelegation: (roomId: string) => Promise<void>

  initializeMatch: (roomId: string) => Promise<string | null>
  delegateMatchState: (roomId: string) => Promise<string | null>
  delegateMatchStream: (roomId: string) => Promise<string | null>
  undelegateMatchState: (roomId: string) => Promise<string | null>

  clearEvents: () => void

  sendPlayerUpdate: (
    update: {
    x: number
    y: number
    z: number
    rotY: number
    animation?: number
    },
    opts?: { allowBaseWallet?: boolean }
  ) => Promise<string | null>
  sendSkill: (
    kind: SkillKind,
    payload?: { dir?: { x: number; y: number; z: number } },
    opts?: { allowBaseWallet?: boolean }
  ) => Promise<string | null>
}

function makeEventId() {
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`
}

function toBigInt(value: unknown): bigint | null {
  if (typeof value === 'bigint') return value
  if (typeof value === 'number' && Number.isFinite(value)) return BigInt(Math.floor(value))
  if (typeof value === 'string' && value.length > 0) {
    try {
      return BigInt(value)
    } catch {
      return null
    }
  }
  if (value && typeof value === 'object') {
    const asAny = value as any
    if (typeof asAny.toString === 'function') {
      try {
        return BigInt(asAny.toString())
      } catch {
        return null
      }
    }
  }
  return null
}

function appendSkillEvent(prev: SkillEvent[], next: SkillEvent) {
  const max = 120
  const merged = [...prev, next]
  return merged.length > max ? merged.slice(merged.length - max) : merged
}

type MagicblockNetEvent = {
  id: string
  dir: 'in' | 'out'
  t: number
  roomId: string
  kind: 'player:update' | 'skill' | 'init' | 'delegate'
  via?: 'base' | 'er'
  player?: string
  seq?: string
  stream?: string
  sig?: string
}

function appendNetEvent(prev: MagicblockNetEvent[], next: MagicblockNetEvent) {
  const max = 260
  const merged = [...prev, next]
  return merged.length > max ? merged.slice(merged.length - max) : merged
}

function quatFromYaw(rotY: number) {
  const half = rotY * 0.5
  return { x: 0, y: Math.sin(half), z: 0, w: Math.cos(half) }
}

function yawFromQuat(q: { x: number; y: number; z: number; w: number }) {
  // Since we only write yaw quaternions (x=z=0), this reduces to 2*atan2(y,w).
  return 2 * Math.atan2(q.y, q.w)
}

function skillKindToId(kind: SkillKind): number {
  switch (kind) {
    case 'dash':
      return 1
    case 'attack01':
      return 2
    case 'attack02':
      return 3
    case 'spin':
      return 4
    case 'dash_attack':
      return 5
    case 'parry':
      return 6
  }
}

function skillIdToKind(id: number): SkillKind | null {
  if (id === 1) return 'dash'
  if (id === 2) return 'attack01'
  if (id === 3) return 'attack02'
  if (id === 4) return 'spin'
  if (id === 5) return 'dash_attack'
  if (id === 6) return 'parry'
  return null
}

async function submitTempTransaction(
  tx: Transaction,
  conn: Connection,
  feePayer: PublicKey,
  sign: (tx: Transaction) => void
) {
  const {
    value: { blockhash, lastValidBlockHeight },
    context: { slot: minContextSlot },
  } = await conn.getLatestBlockhashAndContext('processed')
  tx.recentBlockhash = blockhash
  tx.feePayer = feePayer
  ;(tx as any).signatures = []
  sign(tx)
  const sig = await conn.sendRawTransaction(tx.serialize(), {
    skipPreflight: true,
    minContextSlot,
    maxRetries: 0,
  })
  // For realtime gameplay we don't await confirmation; it would throttle the send rate.
  // We still include lastValidBlockHeight above for callers that want to confirm separately.
  void lastValidBlockHeight
  return sig
}

const DELEGATION_PROGRAM_ID = new PublicKey('DELeGGvXpWV2fqJUhqcF5ZSYMS4JTLjteaAMARRSaeSh')
// Magicblock "magic" accounts (devnet). Used by commit/undelegate instructions.
const MAGIC_PROGRAM_ID = new PublicKey('MRpD64QMAJ7f9RNUiJ2xKhXyRCX2yqYPF57RVABiqpr')
const MAGIC_CONTEXT_ID = new PublicKey('65jHU7DvmYPdPPdbzJJNMPCgSDiCbyrvByY3ZJALfN3m')

const DEFAULT_PROGRAM_ID =
  ((import.meta as any).env?.VITE_CAPS_WARS_PROGRAM_ID as string | undefined) ??
  '99EDguBKX9mVcF22tJgkCd6w5M9RjoQPKgetug6teinz'

let sendPlayerUpdateInFlight = false
let sendSkillInFlight = false

function deriveDelegationPdas(delegatedAccount: PublicKey, ownerProgram: PublicKey) {
  const bufferPda = PublicKey.findProgramAddressSync(
    [Buffer.from('buffer'), delegatedAccount.toBuffer()],
    ownerProgram
  )[0]
  const delegationRecordPda = PublicKey.findProgramAddressSync(
    [Buffer.from('delegation'), delegatedAccount.toBuffer()],
    DELEGATION_PROGRAM_ID
  )[0]
  const delegationMetadataPda = PublicKey.findProgramAddressSync(
    [Buffer.from('delegation-metadata'), delegatedAccount.toBuffer()],
    DELEGATION_PROGRAM_ID
  )[0]
  return { bufferPda, delegationRecordPda, delegationMetadataPda }
}

export const useMagicblockMatchStore = create<MagicblockMatchState>((set, get) => ({
  status: 'disconnected',
  error: null,

  roomId: null,
  programId: DEFAULT_PROGRAM_ID,
  matchStatePda: null,
  matchStreamPda: null,
  streamExists: false,
  matchStateOwner: null,
  matchStreamOwner: null,
  matchStateDelegated: false,
  matchStreamDelegated: false,
  subscriptionId: null,
  subscriptionKind: null,
  subscriptionMode: null,
  pollIntervalId: null,
  pollLastAt: null,
  pollLastFound: false,
  pollLastError: null,
  lastSeqByStream: {},
  events: [],

  players: {},
  skillEvents: [],
  lastSkillByPlayer: {},
  lastSend: null,

  ensureProgram: () => {
    const mb = useMagicblockStore.getState()
    if (!mb.baseConnection) return null
    let programId: PublicKey
    try {
      programId = new PublicKey(get().programId)
    } catch {
      return null
    }

    const walletPk = mb.wallet ? new PublicKey(mb.wallet) : undefined
    const provider = new anchor.AnchorProvider(mb.baseConnection, { publicKey: walletPk } as any, {
      commitment: 'confirmed',
    })

    // Anchor v0.32 Program constructor reads `idl.address` for the programId.
    // Our shipped IDL is generated without `address`, so we inject it from config.
    const idlWithAddress = { ...(CAPS_WARS_IDL as any), address: programId.toBase58() }
    return new anchor.Program(idlWithAddress as any, provider)
  },

  derivePdas: (roomId) => {
    let programId: PublicKey
    try {
      programId = new PublicKey(get().programId)
    } catch {
      set({ error: 'Invalid program id' })
      return null
    }
    const matchState = PublicKey.findProgramAddressSync(
      [Buffer.from('match'), Buffer.from(roomId)],
      programId
    )[0]
    const matchStream = PublicKey.findProgramAddressSync(
      [Buffer.from('stream'), Buffer.from(roomId)],
      programId
    )[0]
    return { matchState, matchStream }
  },

  refreshDelegation: async (roomId) => {
    const mb = useMagicblockStore.getState()
    const baseConn = mb.baseConnection
    if (!baseConn) return

    const pdas = get().derivePdas(roomId)
    if (!pdas) return

    let programPk: PublicKey
    try {
      programPk = new PublicKey(get().programId)
    } catch {
      return
    }

    try {
      const prevStreamDelegated = get().matchStreamDelegated
      const matchStateDer = deriveDelegationPdas(pdas.matchState, programPk)
      const matchStreamDer = deriveDelegationPdas(pdas.matchStream, programPk)

      const [matchStateInfo, matchStreamInfo, matchStateRecord, matchStreamRecord] = await Promise.all([
        baseConn.getAccountInfo(pdas.matchState, 'confirmed'),
        baseConn.getAccountInfo(pdas.matchStream, 'confirmed'),
        baseConn.getAccountInfo(matchStateDer.delegationRecordPda, 'confirmed'),
        baseConn.getAccountInfo(matchStreamDer.delegationRecordPda, 'confirmed'),
      ])

      const matchStateOwner = matchStateInfo?.owner?.toBase58?.() ?? null
      const matchStreamOwner = matchStreamInfo?.owner?.toBase58?.() ?? null

      // Prefer delegation-record existence (most reliable), fall back to owner heuristic.
      const matchStateDelegated =
        !!matchStateRecord || (!!matchStateOwner && matchStateOwner !== programPk.toBase58())
      const matchStreamDelegated =
        !!matchStreamRecord || (!!matchStreamOwner && matchStreamOwner !== programPk.toBase58())

      set({
        matchStateOwner,
        matchStreamOwner,
        matchStateDelegated,
        matchStreamDelegated,
        streamExists: !!matchStreamInfo,
      })

      // If delegation status changed while connected, reconnect so subscriptions move to the right RPC (base vs ER).
      const isSameRoom = get().roomId === roomId
      const isConnected = get().status === 'connected'
      if (isSameRoom && isConnected && prevStreamDelegated !== matchStreamDelegated) {
        // Fire-and-forget reconnect.
        queueMicrotask(() => {
          void get().leave().then(() => get().join(roomId))
        })
      }
    } catch {
      // ignore
    }
  },

  join: async (roomId) => {
    const mb = useMagicblockStore.getState()
    const baseConn = mb.baseConnection
    if (!baseConn) {
      set({ error: 'Magicblock connection not ready' })
      return
    }

    const program = get().ensureProgram()
    if (!program) {
      set({ error: 'Program client not ready' })
      return
    }

    set({
      status: 'connecting',
      error: null,
      roomId,
      players: {},
      skillEvents: [],
      lastSkillByPlayer: {},
      lastSeqByStream: {},
      events: [],
    })

    const pdas = get().derivePdas(roomId)
    if (!pdas) {
      set({ status: 'disconnected' })
      return
    }

    const matchStatePda = pdas.matchState.toBase58()
    const matchStreamPda = pdas.matchStream.toBase58()
    set({ matchStatePda, matchStreamPda })

    // Check existence + delegation using base layer owner.
    await get().refreshDelegation(roomId)

    const isDelegated = get().matchStreamDelegated
    const subConn =
      isDelegated && mb.isEphemeralConnected && mb.ephemeralConnection ? mb.ephemeralConnection : baseConn

    // Magicblock ER lazily "loads" delegated accounts. Similar to `ephemeral-counter-ui`, we nudge it.
    if (subConn === mb.ephemeralConnection) {
      try {
        // This may fail (PDAs can't receive airdrops), but it triggers the lazy refresh on the ER.
        await subConn.requestAirdrop(pdas.matchStream, 1)
      } catch {
        // ignore
      }
    }

    // Subscribe directly to the room's MatchStream PDA (works even when delegated, because it doesn't rely on owner).
    const streamKey = pdas.matchStream.toBase58()
    const streamAccountName = (() => {
      const names = new Set((program.idl.accounts ?? []).map((a) => a.name))
      if (names.has('matchStream')) return 'matchStream'
      if (names.has('MatchStream')) return 'MatchStream'
      return 'matchStream'
    })()
    const processStreamData = (data: Buffer | Uint8Array) => {
      try {
        const decoded: any = program.coder.accounts.decode(streamAccountName as any, data as any)
        const playerPk = (decoded?.player as PublicKey | undefined)?.toBase58?.() ?? ''
        if (!playerPk) return
        const seq = toBigInt(decoded?.seq)
        if (seq === null) return

        const decodedRoomId = typeof decoded?.roomId === 'string' ? decoded.roomId : roomId
        const timestampS = toBigInt(decoded?.timestamp)
        const timestampMs = timestampS !== null ? Number(timestampS) * 1000 : Date.now()

          if (Number(decoded.kind) === 0) {
          const pos = decoded.position as { x: number; y: number; z: number }
          const rot = decoded.rotation as { x: number; y: number; z: number; w: number }
          const rotY = yawFromQuat(rot)
          set((s) => {
            const lastSeq = s.lastSeqByStream[streamKey] ?? 0n
            if (seq <= lastSeq) return {}
              const evt: MagicblockNetEvent = {
                id: `in:${decodedRoomId}:${seq.toString()}`,
                dir: 'in',
                t: timestampMs,
                roomId: decodedRoomId,
                kind: 'player:update',
                via: get().matchStreamDelegated ? 'er' : 'base',
                player: playerPk,
                seq: seq.toString(),
                stream: streamKey,
              }
            return {
              status: 'connected',
              lastSeqByStream: { ...s.lastSeqByStream, [streamKey]: seq },
              events: appendNetEvent(s.events, evt),
              players: {
                ...s.players,
                [playerPk]: {
                  id: playerPk,
                  x: pos.x,
                  y: pos.y,
                  z: pos.z,
                  rotY,
                  t: timestampMs,
                  roomId: decodedRoomId,
                },
              },
            }
          })
          return
        }

          if (Number(decoded.kind) === 1) {
          const kind = skillIdToKind(Number(decoded.skillKind))
          if (!kind) return
          const dir = decoded.skillDir as { x: number; y: number; z: number }
          set((s) => {
            const lastSeq = s.lastSeqByStream[streamKey] ?? 0n
            if (seq <= lastSeq) return {}
            const skillEvt: SkillEvent = {
              id: `mb:${decodedRoomId}:${seq.toString()}`,
              from: playerPk,
              kind,
              t: timestampMs,
              dir,
            }
            const evt: MagicblockNetEvent = {
              id: `in:${decodedRoomId}:${seq.toString()}:skill`,
              dir: 'in',
              t: timestampMs,
              roomId: decodedRoomId,
              kind: 'skill',
              via: get().matchStreamDelegated ? 'er' : 'base',
              player: playerPk,
              seq: seq.toString(),
              stream: streamKey,
            }
            return {
              status: 'connected',
              lastSeqByStream: { ...s.lastSeqByStream, [streamKey]: seq },
              events: appendNetEvent(s.events, evt),
              skillEvents: appendSkillEvent(s.skillEvents, skillEvt),
              lastSkillByPlayer: { ...s.lastSkillByPlayer, [playerPk]: skillEvt },
            }
          })
        }
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err)
        set({ pollLastError: msg })
        console.warn('[magicblock] stream decode failed', err)
      }
    }

    // NOTE: Many RPC endpoints (including Magicblock proxy endpoints) do not provide a reliable websocket.
    // We use polling by default to avoid WS connection spam.
    const subId: number | null = null

    // Polling (HTTP) using the transaction stream.
    // This is important because the `match_stream` account is last-write-wins. Reading account data alone
    // would miss intermediate updates when multiple players write within a poll window.
    let warnedMissing = false
    const pollMs = subConn === mb.ephemeralConnection ? 80 : 200
    const seen = new Set<string>()
    const queue: string[] = []
    const retries = new Map<string, number>()
    const maxSeen = 400
    const maxQueue = 200
    let pollBusy = false
    const pollId = window.setInterval(async () => {
      if (pollBusy) return
      pollBusy = true
      try {
        const sigs = await subConn.getSignaturesForAddress(pdas.matchStream, {
          limit: 25,
          commitment: 'processed',
        } as any)
        set({ pollLastAt: Date.now(), pollLastFound: true })

        // Keep a bounded set of seen signatures so we don't skip events when `getTransaction`
        // is temporarily unavailable (common on ER/proxy RPCs).
        for (const s of sigs.slice().reverse()) {
          if (seen.has(s.signature)) continue
          seen.add(s.signature)
          queue.push(s.signature)
        }
        if (seen.size > maxSeen) {
          // Drop oldest by rebuilding from the queue tail.
          const keep = new Set(queue.slice(-maxSeen))
          seen.clear()
          for (const x of keep) seen.add(x)
        }
        if (queue.length > maxQueue) queue.splice(0, queue.length - maxQueue)

        // Process oldest -> newest, but cap work per tick to avoid stalling the render thread.
        const maxPerTick = 8
        const batch = queue.splice(0, maxPerTick)
        const txs = await Promise.all(
          batch.map(async (sig) => {
            try {
              return {
                sig,
                tx: await subConn.getTransaction(sig, {
                  commitment: 'processed',
                  maxSupportedTransactionVersion: 0,
                } as any),
              }
            } catch {
              return { sig, tx: null as any }
            }
          })
        )

        let processed = 0
        for (const { sig, tx } of txs) {
          if (!tx) {
            const n = (retries.get(sig) ?? 0) + 1
            retries.set(sig, n)
            if (n < 12) queue.push(sig)
            continue
          }
          retries.delete(sig)

          // Find the signature metadata (slot/blockTime/err) if present.
          const meta = sigs.find((x) => x.signature === sig)
          const slot = meta?.slot ?? 0
          const blockTime = meta?.blockTime ?? null

          const msgAny: any = tx.transaction.message as any
          const accountKeys: PublicKey[] = msgAny.staticAccountKeys ?? msgAny.accountKeys ?? []
          const instructions: any[] = msgAny.compiledInstructions ?? msgAny.instructions ?? []

          for (const ix of instructions) {
            const pid: PublicKey | null =
              typeof ix.programIdIndex === 'number'
                ? accountKeys[ix.programIdIndex] ?? null
                : ix.programId
                  ? new PublicKey(ix.programId)
                  : null
            if (!pid) continue
            if (pid.toBase58() !== get().programId) continue

            try {
              const dataBytes: Uint8Array = (() => {
                if (typeof ix.data !== 'string') return ix.data as Uint8Array
                // Web3.js compiled instruction data is typically base58, but some RPCs return base64.
                try {
                  return anchor.utils.bytes.bs58.decode(ix.data)
                } catch {
                  return Buffer.from(ix.data, 'base64')
                }
              })()
              const decodedIx: any = (program.coder.instruction as any).decode(dataBytes)
              if (!decodedIx?.name) continue

              const t = (blockTime ? blockTime * 1000 : Date.now()) || Date.now()
              const ixName = String(decodedIx.name || '')
              const isUpdate = ixName === 'streamUpdatePlayer' || ixName === 'stream_update_player'
              const isSkill = ixName === 'streamCastSkill' || ixName === 'stream_cast_skill'
              if (isUpdate) {
                processed++
                const d: any = decodedIx.data
                const playerPk =
                  (d?.player as PublicKey | undefined)?.toBase58?.() ??
                  (typeof d?.player === 'string' ? d.player : '')
                if (!playerPk) continue
                const pos = d?.position as { x: number; y: number; z: number }
                const rot = d?.rotation as { x: number; y: number; z: number; w: number }
                if (!pos || !rot) continue
                const rotY = yawFromQuat(rot)
                set((st) => ({
                  status: 'connected',
                  events: appendNetEvent(st.events, {
                    id: `in:${roomId}:${sig}:player:update`,
                    dir: 'in',
                    t,
                    roomId,
                    kind: 'player:update',
                    via: get().matchStreamDelegated ? 'er' : 'base',
                    player: playerPk,
                    seq: String(slot),
                    stream: streamKey,
                    sig,
                  }),
                  players: {
                    ...st.players,
                    [playerPk]: {
                      id: playerPk,
                      x: pos.x,
                      y: pos.y,
                      z: pos.z,
                      rotY,
                      roomId,
                    },
                  },
                }))
              } else if (isSkill) {
                processed++
                const d: any = decodedIx.data
                const playerPk =
                  (d?.player as PublicKey | undefined)?.toBase58?.() ??
                  (typeof d?.player === 'string' ? d.player : '')
                const kind = skillIdToKind(Number(d?.kind))
                if (!playerPk || !kind) continue
                const dir = d?.dir ?? { x: 0, y: 0, z: 0 }
                const skillEvt: SkillEvent = {
                  id: `${roomId}:${sig}:skill`,
                  roomId,
                  from: playerPk,
                  kind,
                  t,
                  dir,
                }
                set((st) => ({
                  status: 'connected',
                  events: appendNetEvent(st.events, {
                    id: `in:${roomId}:${sig}:skill`,
                    dir: 'in',
                    t,
                    roomId,
                    kind: 'skill',
                    via: get().matchStreamDelegated ? 'er' : 'base',
                    player: playerPk,
                    seq: String(slot),
                    stream: streamKey,
                    sig,
                  }),
                  skillEvents: appendSkillEvent(st.skillEvents, skillEvt),
                  lastSkillByPlayer: { ...st.lastSkillByPlayer, [playerPk]: skillEvt },
                }))
              }
            } catch {
              // ignore non-anchor / decode failures
            }
          }
        }

        // Fallback: if tx fetch/decode isn't available on this RPC, at least read latest account state.
        if (processed === 0 && pdas.matchStream) {
          try {
            const info = await subConn.getAccountInfo(pdas.matchStream, 'confirmed')
            if (info?.data) processStreamData(info.data)
          } catch {
            // ignore
          }
        }

        if (subConn === mb.ephemeralConnection && sigs.length === 0 && !warnedMissing) {
          warnedMissing = true
          set({ pollLastError: 'ER stream has no signatures yet (may still be loading). Try again or re-Join.' })
        } else {
          warnedMissing = false
          set({ pollLastError: null })
        }
      } catch {
        set({ pollLastAt: Date.now(), pollLastFound: false })
      } finally {
        pollBusy = false
      }
    }, pollMs)

    // Prime once so UI updates immediately.
    try {
      const info = await subConn.getAccountInfo(pdas.matchStream, 'confirmed')
      set({ pollLastAt: Date.now(), pollLastFound: !!info })
      if (info) processStreamData(info.data)
    } catch {
      // ignore
    }

    set({
      subscriptionId: subId,
      subscriptionKind: subConn === mb.ephemeralConnection ? 'ephemeral' : 'base',
      subscriptionMode: 'poll',
      pollIntervalId: pollId,
      status: 'connected',
    })
  },

  leave: async () => {
    const mb = useMagicblockStore.getState()
    const subId = get().subscriptionId
    const pollId = get().pollIntervalId
    const kind = get().subscriptionKind
    const conn =
      kind === 'ephemeral'
        ? mb.ephemeralConnection
        : kind === 'base'
          ? mb.baseConnection
          : null
    if (conn && subId !== null) {
      try {
        await conn.removeAccountChangeListener(subId)
      } catch (err) {
        console.warn('[magicblock] unsubscribe failed', err)
      }
    }
    if (pollId !== null) {
      try {
        clearInterval(pollId)
      } catch {
        // ignore
      }
    }

    set({
      status: 'disconnected',
      error: null,
      roomId: null,
      matchStatePda: null,
      matchStreamPda: null,
      streamExists: false,
      matchStateOwner: null,
      matchStreamOwner: null,
      matchStateDelegated: false,
      matchStreamDelegated: false,
      subscriptionId: null,
      subscriptionKind: null,
      subscriptionMode: null,
      pollIntervalId: null,
      pollLastAt: null,
      pollLastFound: false,
      pollLastError: null,
      players: {},
      skillEvents: [],
      lastSkillByPlayer: {},
      lastSeqByStream: {},
      events: [],
      lastSend: null,
    })
  },

  initializeMatch: async (roomId) => {
    try {
      const mb = useMagicblockStore.getState()
      if (!mb.baseConnection || !mb.sendTransaction || !mb.wallet) {
        set({ error: 'Wallet/base connection not ready' })
        return null
      }

      const program = get().ensureProgram()
      if (!program) {
        set({ error: 'Program client not ready' })
        return null
      }

      const pdas = get().derivePdas(roomId)
      if (!pdas) return null

      const payer = new PublicKey(mb.wallet)
      const seed = Math.floor(Math.random() * 2 ** 31)
      const tx = (await program.methods
        // Anchor method name is camelCased in TS.
        .initializeMatch(roomId, new anchor.BN(seed))
        .accounts({
          matchState: pdas.matchState,
          matchStream: pdas.matchStream,
          payer,
          systemProgram: SystemProgram.programId,
        })
        .transaction()) as Transaction

      const sig = await mb.sendTransaction(tx, mb.baseConnection, { skipPreflight: true })
      set({ streamExists: true })
      await get().refreshDelegation(roomId)
      set((s) => ({
        events: appendNetEvent(s.events, {
          id: `out:${roomId}:init:${makeEventId()}`,
          dir: 'out',
          t: Date.now(),
          roomId,
          kind: 'init',
          via: 'base',
          sig,
        }),
        lastSend: { t: Date.now(), kind: 'init', via: 'base', roomId, sig },
      }))
      try {
        await mb.baseConnection.confirmTransaction(sig, 'confirmed')
      } catch {
        // It's common for wallet simulation/confirm to fail while tx still lands.
      }
      return sig
    } catch (err: any) {
      console.warn('[magicblock] initialize match failed', err)
      set({ error: err?.message || 'Failed to initialize match' })
      return null
    }
  },

  delegateMatchState: async (roomId) => {
    try {
      const mb = useMagicblockStore.getState()
      if (!mb.baseConnection || !mb.sendTransaction || !mb.wallet) {
        set({ error: 'Wallet/base connection not ready' })
        return null
      }

      const program = get().ensureProgram()
      if (!program) {
        set({ error: 'Program client not ready' })
        return null
      }

      const pdas = get().derivePdas(roomId)
      if (!pdas) return null

      const payer = new PublicKey(mb.wallet)
      let programId: PublicKey
      try {
        programId = new PublicKey(get().programId)
      } catch {
        set({ error: 'Invalid program id' })
        return null
      }
      const { bufferPda, delegationRecordPda, delegationMetadataPda } = deriveDelegationPdas(
        pdas.matchState,
        programId
      )
      const tx = (await program.methods
        .delegateMatch(roomId)
        .accounts({
          payer,
          bufferPda,
          delegationRecordPda,
          delegationMetadataPda,
          pda: pdas.matchState,
          ownerProgram: programId,
          delegationProgram: DELEGATION_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .transaction()) as Transaction

      const sig = await mb.sendTransaction(tx, mb.baseConnection, { skipPreflight: true })
      await get().refreshDelegation(roomId)
      set((s) => ({
        events: appendNetEvent(s.events, {
          id: `out:${roomId}:delegate:match:${makeEventId()}`,
          dir: 'out',
          t: Date.now(),
          roomId,
          kind: 'delegate',
          via: 'base',
          sig,
        }),
        lastSend: { t: Date.now(), kind: 'delegate', via: 'base', roomId, sig },
      }))
      try {
        await mb.baseConnection.confirmTransaction(sig, 'confirmed')
      } catch {
        // ignore
      }
      return sig
    } catch (err: any) {
      console.warn('[magicblock] delegate match_state failed', err)
      set({ error: err?.message || 'Failed to delegate match_state' })
      return null
    }
  },

  delegateMatchStream: async (roomId) => {
    try {
      const mb = useMagicblockStore.getState()
      if (!mb.baseConnection || !mb.sendTransaction || !mb.wallet) {
        set({ error: 'Wallet/base connection not ready' })
        return null
      }

      const program = get().ensureProgram()
      if (!program) {
        set({ error: 'Program client not ready' })
        return null
      }

      const pdas = get().derivePdas(roomId)
      if (!pdas) return null

      const payer = new PublicKey(mb.wallet)
      let programId: PublicKey
      try {
        programId = new PublicKey(get().programId)
      } catch {
        set({ error: 'Invalid program id' })
        return null
      }
      const { bufferPda, delegationRecordPda, delegationMetadataPda } = deriveDelegationPdas(
        pdas.matchStream,
        programId
      )
      const tx = (await program.methods
        .delegateStream(roomId)
        .accounts({
          payer,
          bufferPda,
          delegationRecordPda,
          delegationMetadataPda,
          pda: pdas.matchStream,
          ownerProgram: programId,
          delegationProgram: DELEGATION_PROGRAM_ID,
          systemProgram: SystemProgram.programId,
        })
        .transaction()) as Transaction

      const sig = await mb.sendTransaction(tx, mb.baseConnection, { skipPreflight: true })
      await get().refreshDelegation(roomId)
      set((s) => ({
        events: appendNetEvent(s.events, {
          id: `out:${roomId}:delegate:stream:${makeEventId()}`,
          dir: 'out',
          t: Date.now(),
          roomId,
          kind: 'delegate',
          via: 'base',
          sig,
        }),
        lastSend: { t: Date.now(), kind: 'delegate', via: 'base', roomId, sig },
      }))
      try {
        await mb.baseConnection.confirmTransaction(sig, 'confirmed')
      } catch {
        // ignore
      }
      return sig
    } catch (err: any) {
      console.warn('[magicblock] delegate match_stream failed', err)
      set({ error: err?.message || 'Failed to delegate match_stream' })
      return null
    }
  },

  undelegateMatchState: async (roomId) => {
    try {
      const mb = useMagicblockStore.getState()
      if (!mb.baseConnection || !mb.sendTransaction || !mb.wallet) {
        set({ error: 'Wallet/base connection not ready' })
        return null
      }

      const program = get().ensureProgram()
      if (!program) {
        set({ error: 'Program client not ready' })
        return null
      }

      const pdas = get().derivePdas(roomId)
      if (!pdas) return null

      const payer = new PublicKey(mb.wallet)
      const tx = (await program.methods
        .undelegateMatch(roomId)
        .accounts({
          payer,
          matchState: pdas.matchState,
          magicContext: MAGIC_CONTEXT_ID,
          magicProgram: MAGIC_PROGRAM_ID,
        })
        .transaction()) as Transaction

      const sig = await mb.sendTransaction(tx, mb.baseConnection, { skipPreflight: true })
      await get().refreshDelegation(roomId)
      set((s) => ({
        events: appendNetEvent(s.events, {
          id: `out:${roomId}:undelegate:match:${makeEventId()}`,
          dir: 'out',
          t: Date.now(),
          roomId,
          kind: 'delegate',
          via: 'base',
          sig,
        }),
        lastSend: { t: Date.now(), kind: 'undelegate', via: 'base', roomId, sig },
      }))
      try {
        await mb.baseConnection.confirmTransaction(sig, 'confirmed')
      } catch {
        // ignore
      }
      return sig
    } catch (err: any) {
      console.warn('[magicblock] undelegate match_state failed', err)
      set({ error: err?.message || 'Failed to undelegate match_state' })
      return null
    }
  },

  clearEvents: () => set({ events: [] }),

  sendPlayerUpdate: async (update, opts) => {
    try {
      if (sendPlayerUpdateInFlight) return null
      sendPlayerUpdateInFlight = true
      const mb = useMagicblockStore.getState()
      const roomId = get().roomId
      const matchStreamPda = get().matchStreamPda
      if (!roomId || !matchStreamPda) {
        set({ error: 'Join a room first (missing roomId/matchStream).' })
        return null
      }
      const baseConn = mb.baseConnection
      if (!baseConn) {
        set({ error: 'Base connection not ready.' })
        return null
      }

      const program = get().ensureProgram()
      if (!program) {
        set({ error: 'Program client not ready' })
        return null
      }

      const allowBaseWallet = opts?.allowBaseWallet !== false
      const canUseEr =
        get().matchStreamDelegated &&
        mb.isEphemeralConnected &&
        !!mb.ephemeralConnection &&
        !!mb.tempKeypair &&
        !!mb.wallet

      let sig: string
      if (canUseEr) {
        const conn = mb.ephemeralConnection!
        const tx = (await program.methods
          .streamUpdatePlayer(
            roomId,
            new PublicKey(mb.wallet!),
            { x: update.x, y: update.y, z: update.z },
            quatFromYaw(update.rotY),
            Math.max(0, Math.min(255, Math.floor(Number(update.animation ?? 0) || 0)))
          )
          .accounts({
            payer: mb.tempKeypair!.publicKey,
            matchStream: new PublicKey(matchStreamPda),
          })
          .transaction()) as Transaction

        sig = await submitTempTransaction(tx, conn, mb.tempKeypair!.publicKey, (t) =>
          t.sign(mb.tempKeypair!)
        )
      } else {
        // Fallback: send on base layer using the session/temp key so we don't prompt the wallet every tick.
        // This is slower/costly, but keeps multiplayer "working" without requiring delegation.
        if (mb.tempKeypair && (mb.wallet || mb.tempKeypair.publicKey)) {
          const playerPk = mb.wallet ? new PublicKey(mb.wallet) : mb.tempKeypair.publicKey
          const tx = (await program.methods
            .streamUpdatePlayer(
              roomId,
              playerPk,
              { x: update.x, y: update.y, z: update.z },
              quatFromYaw(update.rotY),
              Math.max(0, Math.min(255, Math.floor(Number(update.animation ?? 0) || 0)))
            )
            .accounts({
              payer: mb.tempKeypair.publicKey,
              matchStream: new PublicKey(matchStreamPda),
            })
            .transaction()) as Transaction
          sig = await submitTempTransaction(tx, baseConn, mb.tempKeypair.publicKey, (t) =>
            t.sign(mb.tempKeypair!)
          )
        } else {
          if (!allowBaseWallet) {
            set({ error: 'Wallet fallback disabled (no ER + no temp key).' })
            return null
          }
          if (!mb.wallet || !mb.sendTransaction) {
            set({ error: 'Wallet not ready to send base-layer transactions.' })
            return null
          }
          const tx = (await program.methods
            .streamUpdatePlayer(
              roomId,
              new PublicKey(mb.wallet),
              { x: update.x, y: update.y, z: update.z },
              quatFromYaw(update.rotY),
              Math.max(0, Math.min(255, Math.floor(Number(update.animation ?? 0) || 0)))
            )
            .accounts({
              payer: new PublicKey(mb.wallet),
              matchStream: new PublicKey(matchStreamPda),
            })
            .transaction()) as Transaction

          sig = await mb.sendTransaction(tx, baseConn, { skipPreflight: true })
          try {
            await baseConn.confirmTransaction(sig, 'confirmed')
          } catch {
            // ignore
          }
        }
      }

      set((s) => ({
        events: appendNetEvent(s.events, {
          id: `out:${roomId}:player:update:${makeEventId()}`,
          dir: 'out',
          t: Date.now(),
          roomId,
          kind: 'player:update',
          via: canUseEr ? 'er' : 'base',
          player: mb.wallet ?? undefined,
          sig,
          stream: matchStreamPda,
        }),
        lastSend: {
          t: Date.now(),
          kind: 'player:update',
          via: canUseEr ? 'er' : 'base',
          roomId,
          sig,
        },
      }))
      return sig
    } catch (err: any) {
      set({ error: err?.message || 'Failed to send update' })
      return null
    } finally {
      sendPlayerUpdateInFlight = false
    }
  },

  sendSkill: async (kind, payload, opts) => {
    try {
      if (sendSkillInFlight) return null
      sendSkillInFlight = true
      const mb = useMagicblockStore.getState()
      const roomId = get().roomId
      const matchStreamPda = get().matchStreamPda
      if (!roomId || !matchStreamPda) {
        set({ error: 'Join a room first (missing roomId/matchStream).' })
        return null
      }
      const baseConn = mb.baseConnection
      if (!baseConn) {
        set({ error: 'Base connection not ready.' })
        return null
      }

      const program = get().ensureProgram()
      if (!program) {
        set({ error: 'Program client not ready' })
        return null
      }

      const allowBaseWallet = opts?.allowBaseWallet !== false
      const canUseEr =
        get().matchStreamDelegated &&
        mb.isEphemeralConnected &&
        !!mb.ephemeralConnection &&
        !!mb.tempKeypair &&
        !!mb.wallet

      const dir = payload?.dir ?? { x: 0, y: 0, z: 0 }
      let sig: string
      if (canUseEr) {
        const conn = mb.ephemeralConnection!
        const tx = (await program.methods
          .streamCastSkill(roomId, new PublicKey(mb.wallet!), skillKindToId(kind), dir)
          .accounts({
            payer: mb.tempKeypair!.publicKey,
            matchStream: new PublicKey(matchStreamPda),
          })
          .transaction()) as Transaction

        sig = await submitTempTransaction(tx, conn, mb.tempKeypair!.publicKey, (t) =>
          t.sign(mb.tempKeypair!)
        )
      } else {
        if (mb.tempKeypair && (mb.wallet || mb.tempKeypair.publicKey)) {
          const playerPk = mb.wallet ? new PublicKey(mb.wallet) : mb.tempKeypair.publicKey
          const tx = (await program.methods
            .streamCastSkill(roomId, playerPk, skillKindToId(kind), dir)
            .accounts({
              payer: mb.tempKeypair.publicKey,
              matchStream: new PublicKey(matchStreamPda),
            })
            .transaction()) as Transaction

          sig = await submitTempTransaction(tx, baseConn, mb.tempKeypair.publicKey, (t) =>
            t.sign(mb.tempKeypair!)
          )
        } else {
          if (!allowBaseWallet) {
            set({ error: 'Wallet fallback disabled (no ER + no temp key).' })
            return null
          }
          if (!mb.wallet || !mb.sendTransaction) {
            set({ error: 'Wallet not ready to send base-layer transactions.' })
            return null
          }
          const tx = (await program.methods
            .streamCastSkill(roomId, new PublicKey(mb.wallet), skillKindToId(kind), dir)
            .accounts({
              payer: new PublicKey(mb.wallet),
              matchStream: new PublicKey(matchStreamPda),
            })
            .transaction()) as Transaction

          sig = await mb.sendTransaction(tx, baseConn, { skipPreflight: true })
          try {
            await baseConn.confirmTransaction(sig, 'confirmed')
          } catch {
            // ignore
          }
        }
      }

      set((s) => ({
        events: appendNetEvent(s.events, {
          id: `out:${roomId}:skill:${makeEventId()}`,
          dir: 'out',
          t: Date.now(),
          roomId,
          kind: 'skill',
          via: canUseEr ? 'er' : 'base',
          player: mb.wallet ?? undefined,
          sig,
          stream: matchStreamPda,
        }),
        lastSend: {
          t: Date.now(),
          kind: 'skill',
          via: canUseEr ? 'er' : 'base',
          roomId,
          sig,
        },
      }))
      return sig
    } catch (err: any) {
      set({ error: err?.message || 'Failed to send skill' })
      return null
    } finally {
      sendSkillInFlight = false
    }
  },
}))
