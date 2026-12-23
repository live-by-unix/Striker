# Security architecture

## Transport

All IMAP, SMTP, JMAP, and OAuth traffic uses TLS via rustls with the
webpki-roots certificate bundle. Certificate validation is mandatory and is
never disabled to work around connectivity problems. STARTTLS is required
for submission on port 587 and recommended elsewhere.

## Credentials

- Passwords and app passwords are stored through the OS credential store:
  macOS Keychain, Windows Credential Manager, or the freedesktop Secret
  Service on Linux (via the `keyring` crate).
- OAuth2 access and refresh tokens are stored the same way.
- The SQLite database contains no passwords, tokens, or secrets — only
  account metadata and a pointer-free reference by account id.

## Content handling

- HTML bodies are sanitized before rendering: `<script>`, `<style>`,
  event-handler attributes, `javascript:`/`data:` URL vectors in links,
  and active embeds (`iframe`, `object`, `embed`, `form`, `meta`, `base`)
  are removed.
- Remote images are blocked by default; the user can opt in per message.
- Links are extracted and validated (`http(s)`/`mailto` only) before being
  opened externally.
- Attachments are stored as inert files under the app data directory and
  are never executed. Opening an attachment delegates to the OS file
  handler only on explicit user action.
- MIME parsing is delegated to `mail-parser`, which is fuzzed upstream;
  malformed input produces parse errors, not panics (covered by tests).

## OAuth2

Authorization-code flow with PKCE (S256). State parameters are verified on
callback. No client secrets are embedded in the binary.

## Logging

Error messages are propagated to the UI status bar and standard logging;
credentials are never included in log output.
