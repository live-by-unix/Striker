# IMAP

Striker's IMAP implementation (`src/protocols/imap.rs`) is built on
`async-imap` over tokio with rustls TLS.

## Supported

- LOGIN and SASL XOAUTH2 authentication.
- Implicit TLS (993) and STARTTLS (143).
- Mailbox listing (`LIST`), selection (`EXAMINE`), status (`STATUS`).
- Incremental sync by UID with UIDVALIDITY change detection.
- Fetch of envelopes, flags, internal dates, and full message bodies.
- Flag updates (`STORE`), message move (`UID MOVE`/`COPY`+`STORE`),
  expunge, mailbox create/rename/delete.
- Server-side search (`UID SEARCH`) with SINCE/BEFORE/HEADER/SUBJECT/TEXT
  criteria mapped to local FTS where possible.
- Reconnect on failure with bounded retry; sync state is persisted in SQLite
  (`lastuid:*`, `uidvalidity:*`, `uidnext:*` keys) so restarts resume
  incrementally.

## Notes

- `\Recent` and session flags are tracked but `\Seen` is only set by explicit
  user action (messages are selected with `EXAMINE`).
- IDLE is used opportunistically when the server advertises it; otherwise the
  sync interval drives updates.
