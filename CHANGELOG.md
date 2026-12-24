# Changelog

All notable changes to Striker are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and this project
adheres to [Semantic Versioning](https://semver.org/).

## [1.0.1] - 2026-12-23

### Fixed
- The sidebar (including the **Add Account** button) is now always visible.
  Previously, opening Settings or Add Account replaced the entire window
  content and left no way to navigate back.
- Settings view gained a **← Back** button; Add Account's Back/Cancel buttons
  now return to the inbox instead of the Settings dead end.
- The **Contacts** sidebar entry now renders a real contacts view (previously
  it showed an empty message list) and loads contacts on demand.

## [1.0.0] - 2024-12-23

### Added
- Three-pane desktop email client UI built with Iced (Rust-native GUI).
- IMAP support: mailbox sync, flag tracking, UIDVALIDITY handling, server-side
  search, message move/delete, STARTTLS and implicit TLS.
- SMTP support: STARTTLS and implicit TLS, authenticated sending, attachments,
  HTML + plain-text bodies, CC/BCC, reply/reply-all/forward.
- JMAP support: session discovery, mailbox and message sync over HTTPS+JSON.
- OAuth2 authorization-code + PKCE flow for providers that require it
  (Google, Microsoft), with tokens stored in the OS keychain.
- OS-native credential storage via the system keyring; no plaintext passwords
  in the local database.
- Local-first SQLite storage with FTS5 full-text search, offline reading,
  offline draft composition, and an offline send queue.
- Unified inbox across accounts, conversation threading, starred/read state,
  custom folders, bulk operations, and keyboard-friendly navigation.
- HTML email sanitization: scripts, event handlers, and javascript: URLs are
  stripped; remote images are blocked by default with opt-in loading.
- Desktop notifications for new mail (configurable per account).
- Light, dark, and system themes with customizable accent color and font size.
- Cross-platform builds for macOS (arm64/x86_64), Windows (x86_64/arm64), and
  Linux (x86_64/aarch64).

### Known limitations
- JMAP submission (EmailSubmission) is implemented for compatible servers;
  real-world provider coverage varies.
- Provider-specific OAuth client registration is required for Gmail and
  Microsoft accounts — see docs/accounts.md.
