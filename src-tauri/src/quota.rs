use chrono::{DateTime, Utc};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    env, fs,
    io::Read,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{io::AsyncReadExt, process::Command, time::timeout};

use crate::{
    cred_win::{capture_live_credential, extract_oauth_access_token},
    storage::{self, AppConfig, QuotaData},
};

const MAX_PAYLOAD: usize = 512 * 1024;
const MAX_LOG_BYTES: usize = 4 * 1024 * 1024;
const CLI_NOT_FOUND: &str = "Antigravity CLI was not found. Install agy 1.5.24 or later.";
const BAD_VERSION: &str = "Update Antigravity CLI to 1.5.24 or later.";
const NO_USAGE: &str = "The CLI did not return Gemini quotas. Check your sign-in in agy.";
const NO_ACCOUNT_IDENTITY: &str = "Could not confirm which account the CLI queried.";
static USAGE_QUERY: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Debug, Clone, Serialize)]
pub struct SyncedQuota {
    pub email: String,
    pub quota: QuotaData,
    pub matched_account: bool,
}

// Used to identify the captured Desktop login, and as a verified fallback if CLI log format changes.
pub async fn fetch_google_userinfo_email(access_token: &str) -> Option<String> {
    if access_token.trim().is_empty() {
        return None;
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .build()
        .ok()?;
    let resp = client
        .get("https://www.googleapis.com/oauth2/v2/userinfo")
        .bearer_auth(access_token)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let val: Value = resp.json().await.ok()?;
    val.get("email")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| valid_email(s))
        .map(str::to_owned)
}

fn valid_email(s: &str) -> bool {
    let s = s.trim();
    if s.is_empty() || s.len() > 254 || s.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    !local.is_empty() && !domain.is_empty() && domain.contains('.') && !domain.contains('@')
}

fn cli_exe() -> Result<PathBuf, String> {
    let installed = env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("agy/bin/agy.exe"));
    installed
        .into_iter()
        .chain(env::var_os("PATH").into_iter().flat_map(|paths| {
            env::split_paths(&paths)
                .filter(|p| p.is_absolute())
                .map(|p| p.join("agy.exe"))
                .collect::<Vec<_>>()
        }))
        .find(|p| p.is_absolute() && p.is_file())
        .ok_or_else(|| CLI_NOT_FOUND.into())
}

async fn cli_output(exe: &Path, args: &[&str], limit: Duration) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new(exe);
    // Don't load project-specific configuration from the Panel's working directory.
    cmd.args(args)
        .current_dir(storage::base_dir()?)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .env("AGY_CLI_DISABLE_AUTO_UPDATE", "true");
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = cmd
        .spawn()
        .map_err(|_| "Could not start Antigravity CLI.".to_string())?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or("Could not read Antigravity CLI output.")?
        .take((MAX_PAYLOAD + 1) as u64);
    let mut output = Vec::new();
    let result = timeout(limit, async {
        stdout
            .read_to_end(&mut output)
            .await
            .map_err(|_| "Could not read Antigravity CLI output.")?;
        if output.len() > MAX_PAYLOAD {
            return Err("Antigravity CLI returned too much data.");
        }
        let status = child
            .wait()
            .await
            .map_err(|_| "Could not finish the Antigravity CLI query.")?;
        if !status.success() {
            return Err(NO_USAGE);
        }
        Ok::<_, &str>(())
    })
    .await;
    match result {
        Ok(Ok(())) => Ok(output),
        Ok(Err(err)) => {
            let _ = child.kill().await;
            Err(err.into())
        }
        Err(_) => {
            let _ = child.kill().await;
            Err("Antigravity CLI quota refresh timed out.".into())
        }
    }
}

/// The CLI that last passed the version check, keyed by path, size and modified time,
/// so a routine sync starts one process instead of two until the CLI is updated.
static VERIFIED_CLI: std::sync::Mutex<Option<(PathBuf, u64, Option<SystemTime>)>> =
    std::sync::Mutex::new(None);

async fn checked_cli() -> Result<PathBuf, String> {
    let exe = cli_exe()?;
    let stamp = fs::metadata(&exe).ok().map(|m| (m.len(), m.modified().ok()));
    if let Some((len, modified)) = stamp {
        let cached = VERIFIED_CLI.lock().ok().and_then(|v| v.clone());
        if cached.is_some_and(|(path, l, m)| path == exe && l == len && m == modified) {
            return Ok(exe);
        }
    }
    let raw = cli_output(&exe, &["--version"], Duration::from_secs(5)).await?;
    if !cli_version_supported(std::str::from_utf8(&raw).unwrap_or_default()) {
        return Err(BAD_VERSION.into());
    }
    if let (Some((len, modified)), Ok(mut verified)) = (stamp, VERIFIED_CLI.lock()) {
        *verified = Some((exe.clone(), len, modified));
    }
    Ok(exe)
}

fn cli_version_supported(version: &str) -> bool {
    Version::parse(version.trim().trim_start_matches('v'))
        .is_ok_and(|version| version >= Version::new(1, 5, 24) && version.pre.is_empty())
}

struct TempLogFile(PathBuf);

impl TempLogFile {
    fn create() -> Result<Self, String> {
        let dir = storage::base_dir()?.join("cli-quotas");
        fs::create_dir_all(&dir).map_err(|_| "Could not prepare CLI quota log directory.")?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = dir.join(format!("usage-{}-{nanos}.log", std::process::id()));
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn read_lossy(&self) -> Option<String> {
        let mut file = fs::File::open(&self.0).ok()?;
        let mut buf = Vec::new();
        std::io::Read::by_ref(&mut file)
            .take(MAX_LOG_BYTES as u64)
            .read_to_end(&mut buf)
            .ok()?;
        Some(String::from_utf8_lossy(&buf).into_owned())
    }
}

impl Drop for TempLogFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Extracts the authenticated Google account email logged by `agy --log-file <path> usage --json`.
fn parse_authenticated_email(log_text: &str) -> Option<String> {
    let mut found = None;
    for line in log_text.lines() {
        if let Some((_, rest)) = line.rsplit_once("authenticated successfully as ") {
            let candidate = rest.split_whitespace().next().unwrap_or_default().trim_end_matches([',', '.', ';']);
            if valid_email(candidate) {
                found = Some(candidate.to_owned());
                continue;
            }
        }
        if let Some((_, rest)) = line.rsplit_once("applyAuthResult: email=") {
            let candidate = rest
                .split(|c: char| c == ',' || c.is_whitespace())
                .next()
                .unwrap_or_default();
            if valid_email(candidate) {
                found = Some(candidate.to_owned());
            }
        }
    }
    found
}

/// Runs a single official `agy usage --json` command, captures the exact authenticated
/// account email from that same CLI run (with live keyring verification fallback),
/// and updates only that matching account row in `accounts.json`.
pub async fn sync_cli_quota() -> Result<SyncedQuota, String> {
    let _query = USAGE_QUERY
        .try_lock()
        .map_err(|_| "A CLI quota query is already running.")?;
    let exe = checked_cli().await?;

    // Record live keyring scope before running CLI (used only if log fallback is needed).
    let before_scope = capture_live_credential()
        .ok()
        .and_then(|s| s.user_scope_b64);

    let log_file = TempLogFile::create()?;
    let log_arg = log_file
        .path()
        .to_str()
        .ok_or("Could not create temporary CLI log path.")?;

    let raw = cli_output(
        &exe,
        &["--log-file", log_arg, "usage", "--json"],
        Duration::from_secs(30),
    )
    .await?;

    let root: Value = serde_json::from_slice(&raw).map_err(|_| NO_USAGE)?;
    let quota = parse_usage(&root).ok_or_else(|| NO_USAGE.to_string())?;

    let log_email = log_file
        .read_lossy()
        .as_deref()
        .and_then(parse_authenticated_email);
    drop(log_file);

    let email = match log_email {
        Some(email) => email,
        None => {
            // Fallback: verify live keyring account did not change during the query and resolve via OAuth userinfo.
            let after = capture_live_credential().ok();
            let scope_stable = before_scope.is_some()
                && after.as_ref().and_then(|s| s.user_scope_b64.as_ref()) == before_scope.as_ref();
            let resolved = if scope_stable {
                match after.as_ref().and_then(extract_oauth_access_token) {
                    Some(token) => fetch_google_userinfo_email(&token).await,
                    None => None,
                }
            } else {
                None
            };
            resolved.ok_or_else(|| NO_ACCOUNT_IDENTITY.to_string())?
        }
    };

    let (matched_id, _) = storage::edit_config(|cfg| {
        if let Some(account) = cfg
            .accounts
            .iter_mut()
            .find(|a| a.email.trim().eq_ignore_ascii_case(&email))
        {
            account.quota = quota.clone();
            Ok(Some(account.id.clone()))
        } else {
            Ok(None)
        }
    })?;

    if let Some(ref id) = matched_id {
        // Clear any legacy statusLine sidecar so accounts.json is the sole up-to-date record.
        forget_saved_quota(id);
    }
    crate::watcher::mark_synced_now();

    Ok(SyncedQuota {
        email,
        quota,
        matched_account: matched_id.is_some(),
    })
}

fn bucket(bucket: &Value) -> Option<(u8, Option<String>)> {
    if bucket.get("disabled").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let frac = bucket.get("remaining_fraction")?.as_f64()?;
    if !(0.0..=1.0).contains(&frac) {
        return None;
    }
    let pct = if frac == 1.0 {
        100
    } else {
        ((frac * 100.0).round() as u8).min(99)
    };
    let reset = bucket
        .get("reset_time")
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .filter(|dt| dt.timestamp() > 0)
        .map(|dt| dt.with_timezone(&Utc).to_rfc3339());
    Some((pct, reset))
}

fn add_bucket(quota: &mut QuotaData, window: &str, data: &Value) {
    let (pct_slot, reset_slot) = match window {
        "5h" => (&mut quota.five_pct, &mut quota.five_reset_at),
        "weekly" => (&mut quota.week_pct, &mut quota.week_reset_at),
        _ => return,
    };
    let Some((pct, reset)) = bucket(data) else {
        return;
    };
    if pct_slot.is_none_or(|old| pct < old) || (*pct_slot == Some(pct) && reset_slot.is_none()) {
        *pct_slot = Some(pct);
        *reset_slot = reset;
    }
}

fn complete(mut quota: QuotaData, source: &str) -> Option<QuotaData> {
    if quota.five_pct.is_none() && quota.week_pct.is_none() {
        return None;
    }
    quota.updated_at = Some(Utc::now().to_rfc3339());
    quota.source = Some(source.into());
    Some(quota)
}

fn parse_usage(root: &Value) -> Option<QuotaData> {
    if root.get("status")?.as_str()? != "SUCCESS"
        || root.pointer("/command/name")?.as_str()? != "usage"
    {
        return None;
    }
    let mut quota = QuotaData::default();
    for group in root.pointer("/command/data/groups")?.as_array()? {
        let name = group
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !name.to_ascii_lowercase().starts_with("gemini") {
            continue;
        }
        if let Some(buckets) = group.get("buckets").and_then(Value::as_array) {
            for data in buckets {
                add_bucket(
                    &mut quota,
                    data.get("window")
                        .and_then(Value::as_str)
                        .unwrap_or_default(),
                    data,
                );
            }
        }
    }
    complete(quota, "cli_usage")
}

#[derive(Deserialize, Serialize)]
struct AccountQuota {
    email: String,
    quota: QuotaData,
}

fn cache_path(base: &Path, id: &str) -> Option<PathBuf> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return None;
    }
    Some(base.join("cli-quotas").join(format!("{id}.json")))
}

fn parsed_timestamp(ts: Option<&str>) -> Option<i64> {
    DateTime::parse_from_rfc3339(ts?).ok().map(|dt| dt.timestamp_millis())
}

fn apply_saved_quota_if_newer(account: &mut storage::AccountEntry, saved: AccountQuota) {
    if !account.email.eq_ignore_ascii_case(&saved.email) {
        return;
    }
    let existing_ts = parsed_timestamp(account.quota.updated_at.as_deref());
    let saved_ts = parsed_timestamp(saved.quota.updated_at.as_deref());
    if existing_ts.is_none_or(|cur| saved_ts.is_some_and(|next| next > cur)) {
        account.quota = saved.quota;
    }
}

pub fn overlay_saved_quotas(config: &mut AppConfig) {
    let Ok(base) = storage::base_dir() else {
        return;
    };
    for account in &mut config.accounts {
        let Some(path) = cache_path(&base, &account.id) else {
            continue;
        };
        let Some(saved) = fs::read(path)
            .ok()
            .and_then(|raw| serde_json::from_slice::<AccountQuota>(&raw).ok())
        else {
            continue;
        };
        apply_saved_quota_if_newer(account, saved);
    }
}

pub fn forget_saved_quota(id: &str) {
    if let Some(path) = storage::base_dir()
        .ok()
        .and_then(|base| cache_path(&base, id))
    {
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn official_usage_uses_gemini_groups_only() {
        let mut output = json!({ "status": "SUCCESS", "command": { "name": "usage", "data": { "groups": [
            { "name": "Gemini Models", "buckets": [
                { "window": "5h", "remaining_fraction": 0.4708, "reset_time": "2026-12-07T12:00:00Z" },
                { "window": "weekly", "remaining_fraction": 0.8005 },
            ] },
            { "name": "Claude and GPT models", "buckets": [{ "window": "weekly", "remaining_fraction": 0.50 }] }
        ]}}});
        let quota = parse_usage(&output).expect("usage fixture");
        assert_eq!((quota.five_pct, quota.week_pct), (Some(47), Some(80)));
        assert_eq!(quota.source.as_deref(), Some("cli_usage"));
        output["status"] = json!("ERROR");
        assert!(parse_usage(&output).is_none());
    }

    #[test]
    fn extracts_authenticated_email_from_cli_log() {
        let log = "\
I1207 06:52:42.558694 1 auth.go:157] ChainedAuth: authenticated via keyring (effective: keyring)\n\
I1207 06:52:42.558694 1 server_oauth.go:221] applyAuthResult: email=first@example.test, authMethod=consumer, quotaProject=\n\
I1207 06:52:42.558694 1 server_oauth.go:226] OAuth: authenticated successfully as second@example.test\n";
        assert_eq!(
            parse_authenticated_email(log).as_deref(),
            Some("second@example.test")
        );

        let only_apply = "I1207 06:52:42.558 1 server_oauth.go:221] applyAuthResult: email=only@example.test, authMethod=consumer";
        assert_eq!(
            parse_authenticated_email(only_apply).as_deref(),
            Some("only@example.test")
        );

        assert_eq!(parse_authenticated_email("no auth lines here"), None);
    }

    #[test]
    fn saved_sidecar_only_overlays_matching_email_when_newer() {
        let mut account: storage::AccountEntry = serde_json::from_value(json!({
            "id": "a1", "email": "b@example.test", "bound": true, "color": "purple",
            "quota": { "five_pct": 90, "week_pct": 95, "updated_at": "2026-12-07T12:00:00Z" }
        }))
        .unwrap();

        // Older sidecar must not overwrite newer accounts.json quota
        apply_saved_quota_if_newer(
            &mut account,
            AccountQuota {
                email: "B@example.test".into(),
                quota: QuotaData {
                    five_pct: Some(47),
                    week_pct: Some(80),
                    updated_at: Some("2026-12-07T11:00:00Z".into()),
                    ..Default::default()
                },
            },
        );
        assert_eq!((account.quota.five_pct, account.quota.week_pct), (Some(90), Some(95)));

        // Wrong email must never overwrite
        apply_saved_quota_if_newer(
            &mut account,
            AccountQuota {
                email: "other@example.test".into(),
                quota: QuotaData {
                    five_pct: Some(10),
                    week_pct: Some(20),
                    updated_at: Some("2026-12-07T13:00:00Z".into()),
                    ..Default::default()
                },
            },
        );
        assert_eq!((account.quota.five_pct, account.quota.week_pct), (Some(90), Some(95)));

        // Newer sidecar with matching email applies cleanly
        apply_saved_quota_if_newer(
            &mut account,
            AccountQuota {
                email: "B@example.test".into(),
                quota: QuotaData {
                    five_pct: Some(66),
                    week_pct: Some(77),
                    updated_at: Some("2026-12-07T13:00:00Z".into()),
                    ..Default::default()
                },
            },
        );
        assert_eq!((account.quota.five_pct, account.quota.week_pct), (Some(66), Some(77)));
        assert_eq!(account.color, Some(storage::AccountColor::Purple));
        assert!(cache_path(Path::new("base"), "../a1").is_none());
    }

    #[test]
    fn rejects_unverified_cli_versions_and_malformed_quota() {
        assert!(!cli_version_supported("1.5.22"));
        assert!(!cli_version_supported("1.6.0-beta.1"));
        assert!(cli_version_supported("1.5.24\r\n"));
        assert!(bucket(&json!({"remaining_fraction":1.5})).is_none());
        assert!(bucket(&json!({"remaining_fraction":0.9,"disabled":true})).is_none());
    }
}
