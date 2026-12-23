# Configuration

Striker persists settings in `settings.toml` inside the platform config
directory and all mail data in the platform data directory.

| Platform | Config dir                    | Data dir                     |
| -------- | ----------------------------- | ---------------------------- |
| Linux    | `~/.config/striker`           | `~/.local/share/striker`     |
| macOS    | `~/Library/Application Support/striker` | same |
| Windows  | `%APPDATA%\striker`           | `%APPDATA%\striker`          |

## Settings keys

- `theme`: `light` | `dark` | `system`
- `accent`: hex color, e.g. `#2f6fed`
- `font_size`: base UI font size in px
- `sync_interval_secs`: background sync cadence (per-account override exists)
- `block_remote_images`: privacy toggle (default on)
- `default_signature`: text appended to composed messages
- Notification toggles per account

## Database

`striker.db` (SQLite, WAL mode). Migrations in `migrations/` run
automatically at startup. Do not edit while Striker is running.

## Attachments

Attachment blobs are stored under `<data_dir>/attachments/` and referenced
from `message_attachments.stored_path`.
