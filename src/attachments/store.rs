use crate::email::model::AttachmentMeta;
use crate::utils::{paths, Result, StrikerError};
use std::path::{Path, PathBuf};

/// Save attachment bytes for a message into the local store.
/// Returns the stored relative path.
pub fn save_attachment(message_id: &str, filename: &str, data: &[u8]) -> Result<String> {
    let dir = paths::attachments_for_message(message_id)?;
    let safe = sanitize_filename(filename);
    let path = dir.join(&safe);
    std::fs::write(&path, data)?;
    Ok(path.to_string_lossy().to_string())
}

/// Resolve the on-disk path for an attachment meta.
pub fn resolve_path(meta: &AttachmentMeta, message_id: &str) -> Result<PathBuf> {
    if let Some(p) = &meta.stored_path {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return Ok(pb);
        }
    }
    // Fallback: look in the message attachment dir for a sanitized filename.
    let dir = paths::attachments_for_message(message_id)?;
    let safe = sanitize_filename(&meta.filename);
    let direct = dir.join(&safe);
    if direct.exists() {
        return Ok(direct);
    }
    // Indexed fallback "NNN_name".
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            if e.file_name().to_string_lossy().ends_with(&safe) {
                return Ok(e.path());
            }
        }
    }
    Err(StrikerError::NotFound(format!(
        "attachment {}",
        meta.filename
    )))
}

pub fn sanitize_filename(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "attachment".into());
    base.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Open an attachment with the OS default handler.
pub fn open_attachment(path: &Path) -> Result<()> {
    open::that(path).map_err(|e| StrikerError::Other(format!("cannot open file: {}", e)))
}

/// Reveal in file manager.
pub fn reveal_attachment(path: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn()
            .map_err(|e| StrikerError::Other(e.to_string()))?;
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg("/select,")
            .arg(path)
            .spawn()
            .map_err(|e| StrikerError::Other(e.to_string()))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(parent) = path.parent() {
            open::that(parent).map_err(|e| StrikerError::Other(e.to_string()))?;
        }
    }
    Ok(())
}
