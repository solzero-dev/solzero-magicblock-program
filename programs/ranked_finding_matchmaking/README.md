# ranked_finding_matchmaking_program

On-chain queue program for ranked matchmaking Variant-B (Solana + ER).

This program is scoped to queue lifecycle only:

- collect ready players in queue buckets
- remove matched players from queue
- record a pending matched cohort (`queued_match`)
- commit or cancel that cohort

Canonical escrow + match history remains in `ranked_matchmaking`.

## Instruction Tags

- `0: init_queue(queue_id, region, mode, max_players, stake_lamports, t_ms)`
- `1: queue_upsert_player(queue_id, rating, t_ms)`
- `2: queue_leave_player(queue_id, t_ms)`
- `3: queue_match_players(queue_id, match_id, room_id, player_count, t_ms)`
- `4: queue_settle_match(queue_id, match_id, action, t_ms)`
  - `action=1` commit (players locked out of queue)
  - `action=2` cancel (players re-queued)

## Account Model

- `queue PDA`: `PDA("queue", queue_id_16)`
- `ticket PDA`: `PDA("ticket", queue_id_16, player_pubkey)`
- `queued_match PDA`: `PDA("queued_match", match_id_16)`

## Variant-B Handshake

1. Queue is delegated to ER for realtime updates.
2. Matcher emits `queue_match_players` once cohort is found.
3. Client/host creates canonical room escrow in `ranked_matchmaking` (`create_match_v2`).
4. On successful launch, call `queue_settle_match(..., action=commit)`.
5. If launch fails before gameplay starts, call `queue_settle_match(..., action=cancel)`.

## Build

```bash
cargo check
cargo build-sbf --manifest-path Cargo.toml --sbf-out-dir artifacts
```
