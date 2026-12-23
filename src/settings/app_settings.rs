use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: ThemeMode,
    pub accent: String,
    pub font_size: u16,
    pub sync_interval_secs: u64,
    pub download_attachments: bool,
    pub cache_html: bool,
    pub show_snippets: bool,
    pub conversation_view: bool,
    pub notifications_enabled: bool,
    pub notification_accounts: Vec<String>,
    pub notify_only_when_unfocused: bool,
    pub privacy_hide_snippet: bool,
    pub block_remote_images: bool,
    pub confirm_before_send: bool,
    pub autosave_drafts: bool,
    pub autosave_interval_secs: u64,
    pub default_signature: String,
    pub signatures: Vec<Signature>,
    pub signature_identity_map: std::collections::HashMap<String, String>,
    pub send_read_receipts: bool,
    pub idle_enabled: bool,
    pub max_cached_messages_per_folder: u32,
    pub retention_days: u32,
    pub start_minimized: bool,
    pub check_updates: bool,
    pub custom_shortcuts: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[derive(Default)]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Signature {
    pub id: String,
    pub name: String,
    pub text: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            accent: "#2f6fed".into(),
            font_size: 14,
            sync_interval_secs: 300,
            download_attachments: true,
            cache_html: true,
            show_snippets: true,
            conversation_view: true,
            notifications_enabled: true,
            notification_accounts: Vec::new(),
            notify_only_when_unfocused: false,
            privacy_hide_snippet: false,
            block_remote_images: true,
            confirm_before_send: false,
            autosave_drafts: true,
            autosave_interval_secs: 30,
            default_signature: String::new(),
            signatures: Vec::new(),
            signature_identity_map: std::collections::HashMap::new(),
            send_read_receipts: false,
            idle_enabled: true,
            max_cached_messages_per_folder: 5000,
            retention_days: 0,
            start_minimized: false,
            check_updates: false,
            custom_shortcuts: std::collections::HashMap::new(),
        }
    }
}

impl AppSettings {
    pub fn path() -> crate::utils::Result<std::path::PathBuf> {
        Ok(crate::utils::paths::config_dir()?.join("settings.json"))
    }

    pub fn load() -> Self {
        let path = match Self::path() {
            Ok(p) => p,
            Err(_) => return Self::default(),
        };
        match std::fs::read_to_string(&path) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> crate::utils::Result<()> {
        let path = Self::path()?;
        let tmp = path.with_extension("json.tmp");
        let data = serde_json::to_string_pretty(self)?;
        std::fs::write(&tmp, data)?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }
}
