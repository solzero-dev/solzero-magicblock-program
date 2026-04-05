# SOL ZERO On-Chain Game Server (Ephemeral Rollups)

This is a minimal Anchor program scaffold for SOL ZERO, intended to be used with Magicblock Ephemeral Rollups.

Goals (MVP):

- Match/room state PDA (`MatchState`)
- Per-player state PDA (`PlayerState`)
- Delegate/commit/undelegate flows via `ephemeral-rollups-sdk`
- Emit skill events on-chain (optional, for later client integration)

## Build

```bash
anchor build
```

## Program ID

1. Generate a keypair:

```bash
solana-keygen new -o target/deploy/caps_wars_game_server-keypair.json
```

2. Get the program ID:

```bash
solana address -k target/deploy/caps_wars_game_server-keypair.json
```

3. Update:

- `magicblock-ui-sample/solz-server-solana/Anchor.toml`
- `magicblock-ui-sample/solz-server-solana/programs/caps_wars_game_server/src/lib.rs` (`declare_id!`)

## Devnet deploy (example)

```bash
solana config set --url devnet
anchor deploy --provider.cluster devnet
```
