# Troubleshooting

## Account won't connect

- Verify host/port/TLS in the account editor and run **Test**.
- For Gmail/Outlook "authentication failed": these providers require OAuth2
  or an app-specific password — your normal password will not work. See
  [accounts.md](accounts.md).
- For iCloud: you must generate an app-specific password at
  appleid.apple.com.
- Proton Mail requires the Bridge app running locally.

## Mail not syncing

- Check the status bar for the last sync result; Striker retries
  automatically with backoff.
- IMAP servers that reject `UID MOVE` fall back to `COPY`+`STORE \Deleted`.
- Very large mailboxes sync incrementally — initial sync may take a while.

## Search returns nothing

Search uses the local FTS5 index over cached messages. If a message isn't
cached yet, sync the folder first. Offline search works on cached mail only.

## Notifications missing

- Ensure OS notification permission is granted to Striker.
- Per-account notification settings live in Settings → Notifications.

## Database issues

Striker runs `PRAGMA integrity_check`-safe WAL migrations at startup. If the
DB is corrupted, quit Striker and restore `striker.db` from backup; the app
will rebuild caches on next sync (mail remains on the server).
