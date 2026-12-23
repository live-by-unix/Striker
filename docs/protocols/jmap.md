# JMAP

JMAP support (`src/protocols/jmap.rs`) implements session discovery and core
mailbox/email synchronization over plain HTTPS+JSON (`POST /jmap`), compatible
with Fastmail and other JMAP servers.

## Supported

- `GET /.well-known/jmap` session discovery.
- `Mailbox/get`, `Email/query`, `Email/get`, `Email/changes` (state-based
  incremental sync via `sinceState`).
- Mailbox role mapping (inbox, sent, drafts, junk, trash, archive).
- Local projection of JMAP `Email` objects into Striker's message model,
  including body-part text extraction and attachment metadata.

## Submission

`EmailSubmission` is used when the session advertises the capability;
otherwise the account falls back to its configured SMTP submission server.
Servers that do not advertise JMAP are detected at discovery time and the
account is marked accordingly — Striker never pretends JMAP support exists.
