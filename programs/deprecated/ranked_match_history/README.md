# ranked_match_history (Scaffold)

Scaffold Solana program for ranked match history + important events.

## Purpose

Store authoritative, queryable match lifecycle records on-chain:

- match created
- important events (`kill`, `evacuate`, `winner`)
- finalized winner/reason
- claim markers (anti-double-claim helper)

## Current instruction tags

- `0` `init_config`
- `1` `create_match`
- `2` `append_event`
- `3` `finalize_match`
- `4` `mark_claimed`

## Notes

- This is a scaffold for integration; client/server wiring is intentionally separate.
- Append/finalize/claim are authority-gated (`history_config.authority`).
- Event data uses per-event PDA (`history_event`) so growth doesn't require account reallocation.

## Build

```bash
cargo build-sbf --manifest-path Cargo.toml --sbf-out-dir artifacts
```

Artifacts:

- `artifacts/ranked_match_history_program.so`
- `artifacts/ranked_match_history_program-keypair.json`
