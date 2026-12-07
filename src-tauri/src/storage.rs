use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

static CONFIG_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QuotaData {
    pub five_pct: Option<u8>,
    pub five_reset_at: Option<String>,
    pub week_pct: Option<u8>,
    pub week_reset_at: Option<String>,
    pub updated_at: Option<String>,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountEntry {
    pub id: String,
    pub email: String,
    pub bound: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<AccountColor>,
    #[serde(default)]
    pub quota: QuotaData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountColor {
    Yellow,
    Blue,
    Green,
    Red,
    Purple,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub language: Option<AppLanguage>,
    #[serde(default = "crate::panel_hotkey::default_shortcut")]
    pub panel_hotkey: String,
    #[serde(default)]
    pub panel_pinned: bool,
    #[serde(default = "default_true")]
    pub restart_on_switch: bool,
    #[serde(default = "default_true")]
    pub auto_refresh_on_chat: bool,
    #[serde(default)]
    pub antigravity_exe: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum AppLanguage {
    #[serde(rename = "en")]
    En,
    #[serde(rename = "zh-CN")]
    ZhCn,
}

impl AppLanguage {
    pub fn pick<'a>(self, en: &'a str, zh: &'a str) -> &'a str {
        match self { Self::En => en, Self::ZhCn => zh }
    }
}

fn default_true() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: None,
            panel_hotkey: crate::panel_hotkey::default_shortcut(),
            panel_pinned: false,
            restart_on_switch: true,
            auto_refresh_on_chat: true,
            antigravity_exe: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfig {
    #[serde(default)]
    pub active_id: String,
    #[serde(default)]
    pub accounts: Vec<AccountEntry>,
    #[serde(default)]
    pub settings: AppSettings,
}

pub fn base_dir() -> Result<PathBuf, String> {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map_err(|_| "Cannot resolve user home directory".to_string())?;
    let dir = PathBuf::from(home).join(".agy-accounts");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config dir: {e}"))?;
    Ok(dir)
}

pub fn vault_dir() -> Result<PathBuf, String> {
    let dir = base_dir()?.join("vault");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create vault dir: {e}"))?;
    Ok(dir)
}

pub fn config_path() -> Result<PathBuf, String> {
    Ok(base_dir()?.join("accounts.json"))
}

pub fn next_account_id(accounts: &[AccountEntry]) -> String {
    let existing: HashSet<&str> = accounts.iter().map(|a| a.id.as_str()).collect();
    // Among n + 1 candidates one must be free, regardless of the size of the pool.
    (1..=accounts.len() + 1)
        .map(|n| format!("a{n}"))
        .find(|candidate| !existing.contains(candidate.as_str()))
        .expect("at least one unused account id")
}

fn is_placeholder_email(email: &str) -> bool {
    let lower = email.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "account1@gmail.com" | "account2@gmail.com" | "account3@gmail.com"
    )
}

pub fn load_config() -> Result<AppConfig, String> {
    let _guard = CONFIG_LOCK.lock().map_err(|e| e.to_string())?;
    load_config_locked()
}

pub fn edit_config<T>(
    edit: impl FnOnce(&mut AppConfig) -> Result<T, String>,
) -> Result<(T, AppConfig), String> {
    let _guard = CONFIG_LOCK.lock().map_err(|e| e.to_string())?;
    let mut cfg = load_config_locked()?;
    let result = edit(&mut cfg)?;
    save_config(&cfg)?;
    Ok((result, cfg))
}

fn load_config_locked() -> Result<AppConfig, String> {
    let path = config_path()?;
    if !path.exists() {
        let cfg = AppConfig::default();
        save_config(&cfg)?;
        return Ok(cfg);
    }
    let text = fs::read_to_string(&path).map_err(|e| format!("Failed to read accounts.json: {e}"))?;
    let mut cfg: AppConfig =
        serde_json::from_str(&text).map_err(|e| format!("Invalid accounts.json: {e}"))?;

    let vault = vault_dir()?;
    let mut dirty = false;

    for acc in &mut cfg.accounts {
        acc.bound = vault.join(format!("{}.dpapi", acc.id)).exists();
    }

    // Remove unbound legacy placeholder slots & deduplicate bound accounts with identical email
    let before_len = cfg.accounts.len();
    let mut seen_emails: HashSet<String> = HashSet::new();
    let mut cleaned: Vec<AccountEntry> = Vec::with_capacity(cfg.accounts.len());
    for acc in cfg.accounts.drain(..) {
        if !acc.bound && is_placeholder_email(&acc.email) {
            dirty = true;
            continue;
        }
        let key = acc.email.trim().to_ascii_lowercase();
        if !key.is_empty() && !seen_emails.insert(key) {
            // Clean up duplicate vault file if not shared
            let _ = fs::remove_file(vault.join(format!("{}.dpapi", acc.id)));
            dirty = true;
            continue;
        }
        cleaned.push(acc);
    }
    if cleaned.len() != before_len {
        dirty = true;
    }
    cfg.accounts = cleaned;

    // Ensure active_id points to a valid account if any exist
    if !cfg.accounts.is_empty() && !cfg.accounts.iter().any(|a| a.id == cfg.active_id) {
        cfg.active_id = cfg.accounts[0].id.clone();
        dirty = true;
    } else if cfg.accounts.is_empty() && !cfg.active_id.is_empty() {
        cfg.active_id.clear();
        dirty = true;
    }

    if dirty {
        let _ = save_config(&cfg);
    }
    Ok(cfg)
}

fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let path = config_path()?;
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize accounts.json: {e}"))?;
    fs::write(&tmp, json).map_err(|e| format!("Failed to write temp config: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("Failed to commit accounts.json: {e}"))?;
    Ok(())
}

pub fn default_antigravity_exe() -> Option<PathBuf> {
    let local = std::env::var("LOCALAPPDATA").ok()?;
    let candidate = PathBuf::from(local)
        .join("Programs")
        .join("Antigravity")
        .join("Antigravity.exe");
    if candidate.exists() {
        Some(candidate)
    } else {
        None
    }
}

pub fn resolve_antigravity_exe(cfg: &AppConfig) -> Result<PathBuf, String> {
    if let Some(custom) = &cfg.settings.antigravity_exe {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.exists() {
                return Ok(p);
            }
            return Err(format!("Configured Antigravity executable not found: {trimmed}"));
        }
    }
    default_antigravity_exe()
        .ok_or_else(|| "Antigravity.exe not found in default location; set it in Settings".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(n: usize) -> AccountEntry {
        AccountEntry {
            id: format!("a{n}"),
            email: format!("user{n}@example.test"),
            bound: true,
            color: None,
            quota: QuotaData::default(),
        }
    }

    #[test]
    fn allocates_past_legacy_range_and_ignores_existing_ids() {
        let mut pool: Vec<_> = (1..=1200).map(account).collect();
        assert_eq!(next_account_id(&pool), "a1201");
        pool.remove(17);
        assert_eq!(next_account_id(&pool), "a18");
    }

    #[test]
    fn legacy_account_defaults_to_auto_color_and_unknown_quota() {
        let legacy = r#"{"id":"a1","email":"user1@example.test","bound":true}"#;
        let account: AccountEntry = serde_json::from_str(legacy).unwrap();
        assert_eq!(account.color, None);
        assert_eq!(account.quota.week_pct, None);
    }
}
