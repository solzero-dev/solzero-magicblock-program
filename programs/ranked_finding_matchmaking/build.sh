#!/usr/bin/env bash
set -euo pipefail
cargo check
cargo build-sbf --manifest-path Cargo.toml --sbf-out-dir artifacts
