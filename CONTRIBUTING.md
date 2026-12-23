# Contributing to Striker

Thanks for your interest in Striker. This document describes how to build,
test, and contribute.

## Development setup

You need a recent stable Rust toolchain (see `rust-toolchain` requirements in
CI). GUI builds require the platform's native dependencies:

- **Linux**: `sudo apt install libxcb-render0-dev libxcb-shape0-dev
  libxcb-xfixes0-dev libxkbcommon-dev libssl-dev pkg-config` (Debian/Ubuntu;
  equivalents exist for other distros).
- **macOS**: Xcode command line tools.
- **Windows**: Visual Studio Build Tools with the C++ workload.

## Build, test, lint

```sh
cargo build            # debug build
cargo test             # unit + integration tests
cargo clippy --all-targets
cargo fmt --check
```

## Code conventions

- Async networking uses Tokio; the GUI uses Iced's `Task`/`Subscription`
  model — never block the UI thread.
- All errors flow through `utils::StrikerError`; map lower-level errors at
  module boundaries.
- Secrets live only in the OS keychain (`authentication::credentials`); never
  write passwords or tokens to SQLite or logs.
- Database schema changes require a new file in `migrations/`.

## Reporting issues

Use GitHub Issues. For security vulnerabilities, see SECURITY.md — please do
not open public issues for them.
