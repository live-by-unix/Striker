# Getting started

1. Launch Striker.
2. Click **Add Account** (or the `+` in the sidebar).
3. Pick a provider preset or enter servers manually.
4. For password/app-password providers, enter your credentials — they are
   stored in the OS keychain, not the database.
5. For OAuth2 providers (Google, Microsoft), register an OAuth client and
   paste its client ID — see [accounts.md](accounts.md).
6. Striker connects, discovers mailboxes, and starts syncing in the
   background. You can read cached mail immediately; sync continues in the
   background and retries automatically after network failures.

## First-run tour

- **Left pane**: accounts, unified inbox, folders with unread counts, plus
  Contacts, Add Account, and Settings — the sidebar stays visible on every
  screen, so you can always navigate back to the inbox.
- **Middle pane**: message list — sender, subject, snippet, date; unread and
  starred indicators; attachment badges.
- **Right pane**: full message, sanitized HTML body, attachments, and
  reply/reply-all/forward/archive/delete actions.
- **Composer**: opened with the compose button; drafts autosave.

Keyboard: `Ctrl/⌘+N` new message, `Ctrl/⌘+F` search, `R` reply,
`Delete` trash, `S` star.
