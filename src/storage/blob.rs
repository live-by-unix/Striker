use crate::utils::{paths, Result};
use serde::{Deserialize, Serialize};

/// A local blob stored on disk (attachment body fetched from server).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredBlob {
    pub path: String,
    pub size: u64,
    pub content_type: String,
}

/// Cache directory management for lazily-downloaded content.
pub fn cache_dir() -> Result<std::path::PathBuf> {
    let dir = paths::data_dir()?.join("cache");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn blob_path(key: &str) -> Result<std::path::PathBuf> {
    Ok(cache_dir()?.join(key))
}

pub fn write_blob(key: &str, data: &[u8]) -> Result<StoredBlob> {
    let path = blob_path(key)?;
    std::fs::write(&path, data)?;
    Ok(StoredBlob {
        path: path.to_string_lossy().to_string(),
        size: data.len() as u64,
        content_type: "application/octet-stream".into(),
    })
}

pub fn read_blob(path: &str) -> Result<Vec<u8>> {
    Ok(std::fs::read(path)?)
}
