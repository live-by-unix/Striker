# Security Policy

## Supported versions

| Version | Supported |
| ------- | --------- |
| 1.0.x   | Yes       |

## Reporting a vulnerability

Please report security vulnerabilities privately to the repository owner via
GitHub's private vulnerability reporting ("Security" tab → "Report a
vulnerability"), or by opening a draft issue marked as security-sensitive.
Do not disclose details publicly before a fix is available.

## Security architecture notes

- All network traffic uses TLS with certificate validation (rustls +
  webpki-roots). Certificate validation is never disabled.
- Passwords and OAuth tokens are stored in the OS credential store
  (Keychain / Credential Manager / Secret Service), never in SQLite.
- HTML email bodies are sanitized before display: `<script>`, event handlers,
  `javascript:` URLs, and active embeds are removed. Remote images are blocked
  by default.
- Attachments are never executed; they are stored as files and opened only on
  explicit user action.
- OAuth2 uses authorization-code flow with PKCE; no client secrets are shipped.
