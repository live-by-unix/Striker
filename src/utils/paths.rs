use crate::utils::error::{Result, StrikerError};
use directories::ProjectDirs;
use std::path::PathBuf;

pub fn data_dir() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("dev", "striker", "Striker")
        .ok_or_else(|| StrikerError::Other("cannot determine data directory".into()))?;
    let dir = dirs.data_dir().to_path_buf();
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn db_path() -> Result<PathBuf> {
    Ok(data_dir()?.join("striker.db"))
}

pub fn attachments_dir() -> Result<PathBuf> {
    let dir = data_dir()?.join("attachments");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn config_dir() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("dev", "striker", "Striker")
        .ok_or_else(|| StrikerError::Other("cannot determine config directory".into()))?;
    let dir = dirs.config_dir().to_path_buf();
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn attachments_for_message(message_id: &str) -> Result<PathBuf> {
    let dir = attachments_dir()?.join(message_id);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}
