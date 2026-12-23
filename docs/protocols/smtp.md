# SMTP

SMTP sending (`src/protocols/smtp.rs`) uses `lettre`'s async transport.

## Supported

- Implicit TLS (465) and STARTTLS (587); plaintext only for explicitly
  configured local relays.
- Password authentication and XOAUTH2 (for OAuth2 accounts).
- `EHLO`/`AUTH` negotiation, `MAIL FROM`/`RCPT TO`/`DATA` via lettre's
  envelope API; BCC recipients are included in the envelope but stripped
  from headers.
- Attachments via MIME (`multipart/mixed`), HTML and plain-text alternative
  bodies, custom Message-ID, In-Reply-To/References for threading.
- Delivery failures are surfaced per message; the outbox retries with
  backoff and preserves the message for manual inspection.
