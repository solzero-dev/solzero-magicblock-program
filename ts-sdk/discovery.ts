import type { Connection } from '@solana/web3.js'

export type MagicblockDiscoveredMatch = {
  roomId: string
  matchStatePda: string
  matchStreamPda: string
  updatedAtMs?: number
}

export type MagicblockMatchDiscovery = {
  supported: boolean
  listMatches: () => Promise<MagicblockDiscoveredMatch[]>
}

/**
 * Scaffold-only match discovery.
 *
 * The current Magicblock MVP joins by `roomId` (typed by the user) and subscribes
 * to the match stream PDA. Proper discovery usually needs either:
 * - an indexer, or
 * - a small "registry" program/account that tracks active matches.
 *
 * This function returns a safe stub that never breaks the current flow.
 * Wire it up later once a registry program is deployed.
 */
export function createMagicblockDiscovery(_opts: { connection: Connection }): MagicblockMatchDiscovery {
  return {
    supported: false,
    listMatches: async () => [],
  }
}
