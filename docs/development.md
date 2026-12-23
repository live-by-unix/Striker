# Development

## Requirements

- Rust stable (1.85+; see CI for the exact toolchain).
- Platform GUI deps (Linux example):
  `sudo apt install libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
  libxkbcommon-dev libssl-dev pkg-config cmake`

## Commands

```sh
cargo build                 # debug build
cargo run                   # launch the app
cargo test                  # unit + integration tests
cargo clippy --all-targets  # lints
cargo fmt                   # format
```

## Layout

See [architecture.md](architecture.md). Protocol clients are in
`src/protocols/`, storage in `src/database/`, the sync loop in
`src/sync/`, and the entire Iced UI in `src/ui/`.

## Tests

`tests/core.rs` covers MIME parsing/building round-trips, threading,
sanitization, and link safety. `tests/db.rs` covers repository CRUD,
flags, moves, attachments, drafts, outbox, and FTS search against
in-memory SQLite.

## Releasing

`.github/workflows/release.yml` builds all platform targets on tag push and
attaches binaries + checksums to the GitHub release.
