use semver::Version;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex;

const REPOSITORY: Option<&str> = option_env!("ANTIGRAVITY_PANEL_REPOSITORY");
const INSTALLER: &str = "Antigravity_Panel_Setup.exe";
const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum Status {
    Idle,
    Unconfigured,
    Current,
    Unavailable,
    Available { version: String },
}

#[derive(Clone, Serialize)]
pub struct UpdateInfo {
    current: &'static str,
    #[serde(flatten)]
    status: Status,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

static LAST: Mutex<Option<(Instant, Status)>> = Mutex::const_new(None);

fn repository() -> Option<&'static str> {
    let repo = REPOSITORY?;
    let (owner, name) = repo.split_once('/')?;
    let valid = |s: &str| {
        !s.is_empty() && s != "." && s != ".."
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    (valid(owner) && valid(name)).then_some(repo)
}

fn release_status(release: Release, current: &str) -> Option<Status> {
    let version = Version::parse(release.tag_name.trim_start_matches('v')).ok()?;
    if release.draft || release.prerelease || !version.pre.is_empty() {
        return None;
    }
    if version <= Version::parse(current).ok()? {
        return Some(Status::Current);
    }
    release.assets.iter().any(|a| a.name == INSTALLER)
        .then(|| Status::Available { version: version.to_string() })
}

async fn fetch(repo: &str) -> Option<Status> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("Antigravity_Panel/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none())
        .build().ok()?;
    let release = client.get(format!("https://api.github.com/repos/{repo}/releases/latest"))
        .header("Accept", "application/vnd.github+json")
        .send().await.ok()?.error_for_status().ok()?.json().await.ok()?;
    release_status(release, CURRENT)
}

fn info(status: Status) -> UpdateInfo {
    UpdateInfo { current: CURRENT, status }
}

#[tauri::command]
pub async fn get_update_info() -> UpdateInfo {
    if repository().is_none() {
        return info(Status::Unconfigured);
    }
    // Avoid holding up a settings panel opening during the silent startup request.
    let state = LAST.try_lock().ok().and_then(|cached| cached.as_ref().map(|(_, s)| s.clone()));
    info(state.unwrap_or(Status::Idle))
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> UpdateInfo {
    let Some(repo) = repository() else { return info(Status::Unconfigured) };
    let mut cache = LAST.lock().await;
    if let Some((when, state)) = cache.as_ref() {
        if when.elapsed() < Duration::from_secs(5) {
            return info(state.clone());
        }
    }
    let status = fetch(repo).await.unwrap_or(Status::Unavailable);
    *cache = Some((Instant::now(), status.clone()));
    let result = info(status);
    let _ = app.emit("update-status", &result);
    result
}

#[tauri::command]
pub async fn open_update_download() -> Result<(), String> {
    let repo = repository().ok_or("No release repository configured")?;
    let is_available = matches!(
        LAST.lock().await.as_ref().map(|(_, status)| status),
        Some(Status::Available { .. })
    );
    if !is_available {
        return Err("Check for an available update first".into());
    }
    crate::system_win::open_https(&format!(
        "https://github.com/{repo}/releases/latest/download/{INSTALLER}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_newer_stable_installers_are_offered() {
        let result = |tag: &str, asset, prerelease| release_status(Release {
            tag_name: tag.into(), draft: false, prerelease,
            assets: if asset { vec![Asset { name: INSTALLER.into() }] } else { vec![] },
        }, "0.1.9");
        assert!(matches!(result("v0.1.10", true, false), Some(Status::Available { .. })));
        assert!(matches!(result("v0.1.9", true, false), Some(Status::Current)));
        assert!(result("v0.2.0", false, false).is_none());
        assert!(result("v0.2.0-beta.1", true, true).is_none());
    }
}
