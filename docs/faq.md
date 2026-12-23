# FAQ

**Is Striker free?** Yes — BSD 3-Clause licensed, no paid tier, no backend.

**Does it work offline?** Reading cached mail, searching, and composing
drafts work fully offline. Sending queues and retries when connectivity
returns.

**Why do I need to register an OAuth app for Gmail?** Google no longer
allows third-party email clients to use shared OAuth client IDs for Gmail
IMAP scope. Striker follows the same model as other open-source clients:
you register a free "Desktop" OAuth client and paste its ID once.

**Does Striker support Gmail/Outlook REST APIs?** No — deliberately. It uses
standard IMAP/SMTP/JMAP so it works with any compliant server.

**Where is my mail stored?** A local SQLite cache plus attachment blobs in
the platform data directory. Credentials live in the OS keychain.

**Does it run on ARM Linux / Windows ARM64?** Yes — release builds target
`aarch64` Linux and Windows ARM64.
