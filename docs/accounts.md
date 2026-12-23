# Accounts

Striker supports unlimited accounts with multiple sender identities per
account, plus a unified inbox across all of them.

## Provider presets

The account wizard offers presets for common providers. Each preset fills in
the correct IMAP/SMTP hosts, ports, and TLS mode:

- **Gmail** — IMAP `imap.gmail.com:993` (SSL), SMTP `smtp.gmail.com:465`.
  Google requires OAuth2 (or an app password with 2-Step Verification).
- **Outlook / Microsoft 365** — IMAP `outlook.office365.com:993`,
  SMTP `smtp.office365.com:587` (STARTTLS). Modern tenants require OAuth2.
- **Yahoo Mail** — IMAP `imap.mail.yahoo.com:993`, SMTP
  `smtp.mail.yahoo.com:465`. Requires an app password.
- **iCloud Mail** — IMAP `imap.mail.me.com:993`, SMTP
  `smtp.mail.me.com:587`. Requires an app-specific password.
- **Fastmail** — IMAP `imap.fastmail.com:993`, SMTP
  `smtp.fastmail.com:465`. App password or OAuth2.
- **Proton Mail** — requires **Proton Mail Bridge** running locally; point
  Striker at the Bridge's IMAP/SMTP ports (typically 1143/1025).
- **Custom / self-hosted** — any IMAP+SMTP server.

## OAuth2 setup

For providers that require OAuth2 (Gmail, Microsoft), Striker implements the
standard authorization-code flow with PKCE. **You must register your own
OAuth client** with the provider — Striker does not ship shared client IDs.

1. Create an OAuth client in the provider's developer console.
2. Add the redirect URI `http://127.0.0.1:8409/callback`.
3. Paste the client ID into the account form's OAuth client ID field.

Tokens and refresh tokens are stored in the OS keychain. Refresh happens
automatically.

- **Google**: console.cloud.google.com → APIs & Services → Credentials →
  OAuth client ID (Desktop app). Enable the Gmail API. Scopes:
  `https://mail.google.com/`.
- **Microsoft**: portal.azure.com → App registrations → New registration
  (Mobile and desktop). Delegated permissions: `IMAP.AccessAsUser.All`,
  `SMTP.Send`, `offline_access`, `User.Read`.

## Manual configuration

Every account exposes full manual control: incoming/outgoing host, port, TLS
mode (implicit / STARTTLS / none), username, auth method (password or
OAuth2), and per-account sync interval.

## Connection testing

The account editor's **Test** button verifies IMAP login and SMTP auth
without sending mail.
