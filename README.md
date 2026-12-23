# Striker

**A modern, Rust-powered, cross-platform open-source desktop email client supporting IMAP, SMTP, and JMAP.**

Striker is a local-first email client inspired by Thunderbird and Apple Mail.
It speaks standard email protocols directly — no proprietary APIs, no
Striker-operated backend — and keeps your mail cached locally in SQLite so it
works fully offline.

![License](https://img.shields.io/badge/license-BSD--3--Clause-blue)
![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey)
![Rust](https://img.shields.io/badge/rust-1.85%2B-orange)

## Features

- **Protocols**: IMAP (with flag sync, UIDVALIDITY tracking, server search,
  move/delete), SMTP (STARTTLS/implicit TLS, attachments, HTML+text), and JMAP
  session sync.
- **Accounts**: unlimited accounts, multiple identities, unified inbox,
  automatic provider presets, manual server configuration, connection testing.
- **OAuth2**: authorization-code + PKCE for providers that require it
  (Google, Microsoft). Register your own OAuth client — see
  [docs/accounts.md](docs/accounts.md).
- **Local-first**: SQLite storage with FTS5 full-text search, offline reading,
  offline drafts, and an automatic retry queue for outbound mail.
- **Security**: TLS everywhere, OS keychain credential storage, sanitized HTML
  rendering, remote-image blocking, no secrets in the database.
- **UI**: three-pane layout, conversation threading, starred/unread state,
  rich composer with attachments and drafts, light/dark/system themes,
  customizable accent and font size, desktop notifications.

## Installation

Prebuilt binaries are attached to each
[GitHub Release](https://github.com/live-by-unix/Striker/releases).

| Platform | Formats |
| -------- | ------- |
| macOS    | Apple Silicon & Intel (`.dmg`, `.zip`) |
| Windows  | x86_64 & ARM64 (`.msi`, `.exe`) |
| Linux    | x86_64 & ARM64 (`.AppImage`, `.deb`, `.rpm`, `.tar.gz`) |

On Linux you can also build from source (see below).

## Building from source

```sh
git clone https://github.com/live-by-unix/Striker.git
cd Striker
cargo build --release
```

GUI dependencies: see [CONTRIBUTING.md](CONTRIBUTING.md#development-setup).

## Configuration

Striker stores its database and attachments under the platform data directory
(`~/.local/share/striker` on Linux, `~/Library/Application Support/striker`
on macOS, `%APPDATA%\striker` on Windows). Credentials are kept in the OS
keychain. See [docs/](docs/) for full documentation.

## Documentation

- [Getting started](docs/getting-started.md)
- [Account setup (Gmail, Outlook, iCloud, Fastmail, Proton Bridge, custom)](docs/accounts.md)
- [Protocols: IMAP](docs/protocols/imap.md) · [SMTP](docs/protocols/smtp.md) · [JMAP](docs/protocols/jmap.md)
- [Security architecture](docs/security.md)
- [Architecture](docs/architecture.md)
- [Configuration](docs/configuration.md)
- [Troubleshooting](docs/troubleshooting.md)
- [FAQ](docs/faq.md)
- [Development](docs/development.md)

## Project website

A static project site lives in [`website/`](website/) and is ready for
Cloudflare Pages or any static host.

## License

BSD 3-Clause — see [LICENSE](LICENSE).
