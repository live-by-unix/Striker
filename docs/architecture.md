# Architecture

Striker is a single Rust binary: an Iced GUI on top of a local-first engine.
All modules live under `src/`.

## Layers

```
ui/            Iced widgets: app state (StrikerApp), update loop, views
protocols/     imap.rs, smtp.rs, jmap.rs — network protocol clients
sync/          engine.rs — background mailbox sync + outbox processing
email/         model.rs (types), parse.rs (mail-parser), build.rs
               (mail-builder), thread.rs (conversation threading)
database/      db.rs (pool+migrations), repo.rs (all SQL)
accounts/      manager.rs (connect/test), providers.rs (presets)
authentication/ credentials.rs (keyring), oauth2.rs (PKCE flow)
storage/       blob.rs — attachment blob storage
search/        fts.rs — query parsing; FTS5 lives in SQLite
security/      sanitize.rs — HTML sanitization, link safety
notifications/ desktop.rs — OS notifications
settings/      settings.rs — persisted app settings
utils/         errors, paths, time helpers
```

## Data flow

1. `sync::engine` connects per account (IMAP or JMAP), fetches new UIDs /
   JMAP states, parses raw messages (`email::parse`), and upserts into
   SQLite (`database::repo`).
2. `repo::upsert_message` dedups on `(account, mailbox, uid)` /
   `message_id`, maintains the FTS5 index, and updates mailbox counts.
3. The UI subscribes to a tick; `update.rs` issues `Task`s that load views
   from SQLite and dispatch protocol actions. All network work happens in
   `Task::perform` — the UI never blocks.
4. Outgoing mail is built by `email::build`, queued in the `outbox` table,
   and sent by the sync engine with retry; offline sends queue until the
   network returns.

## Key decisions

- **Iced 0.13** for a fully Rust GUI (no webview).
- **SQLite + sqlx** for local-first storage; FTS5 for search.
- **async-imap / lettre / mail-parser / mail-builder** for protocol work.
- **Keyring crate** for OS credential storage.
- **rustls + webpki-roots** — no OpenSSL dependency, no cert-validation
  bypasses.
- Threading is header-based (In-Reply-To/References normalization) with a
  subject fallback.
