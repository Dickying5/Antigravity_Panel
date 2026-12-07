use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::storage::vault_dir;

pub const CRED_TARGET: &str = "gemini:antigravity";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CredentialSnapshot {
    pub target_name: String,
    pub username: Option<String>,
    pub persist: u32,
    pub blob_b64: String,
    pub user_scope_b64: Option<String>,
    pub last_login_username: Option<String>,
}

impl CredentialSnapshot {
    pub fn matches_email(&self, email: &str) -> bool {
        self.last_login_username.as_deref()
            .is_some_and(|live| !live.trim().is_empty() && live.trim().eq_ignore_ascii_case(email.trim()))
    }
}

#[cfg(test)]
mod tests {
    use super::CredentialSnapshot;

    #[test]
    fn live_snapshot_requires_matching_account_identity() {
        let mut snapshot = CredentialSnapshot {
            target_name: String::new(),
            username: None,
            persist: 0,
            blob_b64: String::new(),
            user_scope_b64: None,
            last_login_username: Some("Live@Example.test".into()),
        };
        assert!(snapshot.matches_email("live@example.test"));
        assert!(!snapshot.matches_email("marked-current@example.test"));
        snapshot.last_login_username = None;
        assert!(!snapshot.matches_email("live@example.test"));
    }
}

fn roaming_antigravity_dir() -> Option<PathBuf> {
    std::env::var("APPDATA")
        .ok()
        .map(|a| PathBuf::from(a).join("Antigravity"))
}

pub fn detect_current_email() -> Option<String> {
    let app_storage = roaming_antigravity_dir()?.join("app_storage.json");
    let raw = fs::read_to_string(app_storage).ok()?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    val.get("agy.onboarding.lastLoginUsername")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn update_app_storage_email(email: &str) {
    let Some(dir) = roaming_antigravity_dir() else {
        return;
    };
    let path = dir.join("app_storage.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        return;
    };
    let Ok(mut val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return;
    };
    if let Some(obj) = val.as_object_mut() {
        obj.insert(
            "agy.onboarding.lastLoginUsername".to_string(),
            serde_json::Value::String(email.to_string()),
        );
        if let Ok(serialized) = serde_json::to_string_pretty(&val) {
            let _ = fs::write(&path, serialized);
        }
    }
}

pub fn extract_oauth_access_token(snap: &CredentialSnapshot) -> Option<String> {
    let bytes = B64.decode(&snap.blob_b64).ok()?;
    let val: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    val.get("token").unwrap_or(&val).get("access_token")?
        .as_str().map(str::to_owned)
}

pub fn save_encrypted_slot(slot_id: &str, snap: &CredentialSnapshot) -> Result<(), String> {
    let json = serde_json::to_vec(snap).map_err(|e| format!("Serialize snapshot failed: {e}"))?;
    let protected = dpapi_protect(&json)?;
    let path = vault_dir()?.join(format!("{slot_id}.dpapi"));
    fs::write(&path, protected).map_err(|e| format!("Write vault slot failed: {e}"))?;
    Ok(())
}

pub fn load_encrypted_slot(slot_id: &str) -> Result<CredentialSnapshot, String> {
    let path = vault_dir()?.join(format!("{slot_id}.dpapi"));
    if !path.exists() {
        return Err(format!("No saved credential for slot {slot_id}"));
    }
    let encrypted = fs::read(&path).map_err(|e| format!("Read vault slot failed: {e}"))?;
    let plain = dpapi_unprotect(&encrypted)?;
    serde_json::from_slice(&plain).map_err(|e| format!("Corrupt vault slot: {e}"))
}

pub fn delete_encrypted_slot(slot_id: &str) -> Result<(), String> {
    let path = vault_dir()?.join(format!("{slot_id}.dpapi"));
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("Remove vault slot failed: {e}"))?;
    }
    Ok(())
}

#[cfg(windows)]
mod win_impl {
    use super::*;
    use std::ptr;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    };
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN,
    };

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe fn from_wide_ptr(p: *mut u16) -> Option<String> {
        if p.is_null() {
            return None;
        }
        let mut len = 0usize;
        while *p.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(p, len);
        Some(String::from_utf16_lossy(slice))
    }

    pub fn dpapi_protect(data: &[u8]) -> Result<Vec<u8>, String> {
        let mut in_blob = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &mut in_blob,
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok == 0 {
            return Err("DPAPI CryptProtectData failed".to_string());
        }
        let result = unsafe {
            let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
            let vec = slice.to_vec();
            LocalFree(out_blob.pbData as _);
            vec
        };
        Ok(result)
    }

    pub fn dpapi_unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
        let mut in_blob = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &mut in_blob,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok == 0 {
            return Err("DPAPI CryptUnprotectData failed".to_string());
        }
        let result = unsafe {
            let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
            let vec = slice.to_vec();
            LocalFree(out_blob.pbData as _);
            vec
        };
        Ok(result)
    }

    pub fn capture_live_credential() -> Result<CredentialSnapshot, String> {
        let target_w = to_wide_null(CRED_TARGET);
        let mut cred_ptr: *mut CREDENTIALW = ptr::null_mut();
        let ok = unsafe { CredReadW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0, &mut cred_ptr) };
        if ok == 0 || cred_ptr.is_null() {
            return Err(
                "No Antigravity login found in Windows Credential Manager. Sign in inside Antigravity first."
                    .to_string(),
            );
        }

        let (username, persist, blob) = unsafe {
            let c = &*cred_ptr;
            let user = from_wide_ptr(c.UserName);
            let persist = c.Persist;
            let blob = if !c.CredentialBlob.is_null() && c.CredentialBlobSize > 0 {
                std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec()
            } else {
                Vec::new()
            };
            CredFree(cred_ptr as _);
            (user, persist, blob)
        };

        if blob.is_empty() {
            return Err("Antigravity credential blob is empty".to_string());
        }

        let user_scope_b64 = roaming_antigravity_dir()
            .map(|d| d.join("credential-user-scope"))
            .and_then(|p| fs::read(p).ok())
            .map(|b| B64.encode(b));

        let last_login_username = detect_current_email();

        Ok(CredentialSnapshot {
            target_name: CRED_TARGET.to_string(),
            username,
            persist: if persist == 0 {
                CRED_PERSIST_LOCAL_MACHINE
            } else {
                persist
            },
            blob_b64: B64.encode(blob),
            user_scope_b64,
            last_login_username,
        })
    }

    pub fn restore_live_credential(snap: &CredentialSnapshot, fallback_email: Option<&str>) -> Result<(), String> {
        let mut blob = B64
            .decode(&snap.blob_b64)
            .map_err(|e| format!("Invalid credential encoding: {e}"))?;
        let mut target_w = to_wide_null(&snap.target_name);
        let mut user_w = snap.username.as_deref().map(to_wide_null);

        let mut cred = CREDENTIALW {
            Flags: 0,
            Type: CRED_TYPE_GENERIC,
            TargetName: target_w.as_mut_ptr(),
            Comment: ptr::null_mut(),
            LastWritten: unsafe { std::mem::zeroed() },
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: if snap.persist == 0 {
                CRED_PERSIST_LOCAL_MACHINE
            } else {
                snap.persist
            },
            AttributeCount: 0,
            Attributes: ptr::null_mut(),
            TargetAlias: ptr::null_mut(),
            UserName: user_w
                .as_mut()
                .map(|v| v.as_mut_ptr())
                .unwrap_or(ptr::null_mut()),
        };

        let ok = unsafe { CredWriteW(&mut cred, 0) };
        if ok == 0 {
            return Err("Windows CredWriteW failed while switching account".to_string());
        }

        if let (Some(scope_b64), Some(dir)) = (&snap.user_scope_b64, roaming_antigravity_dir()) {
            if let Ok(scope_bytes) = B64.decode(scope_b64) {
                let _ = fs::write(dir.join("credential-user-scope"), scope_bytes);
            }
        }

        if let Some(email) = snap.last_login_username.as_deref().or(fallback_email) {
            if email.contains('@') {
                update_app_storage_email(email);
            }
        }

        Ok(())
    }

    pub fn clear_live_credential() -> Result<(), String> {
        let target_w = to_wide_null(CRED_TARGET);
        unsafe {
            let _ = CredDeleteW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0);
        }
        if let Some(dir) = roaming_antigravity_dir() {
            let _ = fs::remove_file(dir.join("credential-user-scope"));
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod win_impl {
    use super::*;
    pub fn dpapi_protect(data: &[u8]) -> Result<Vec<u8>, String> {
        Ok(data.to_vec())
    }
    pub fn dpapi_unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
        Ok(data.to_vec())
    }
    pub fn capture_live_credential() -> Result<CredentialSnapshot, String> {
        Err("Windows Credential Manager is only supported on Windows".to_string())
    }
    pub fn restore_live_credential(_snap: &CredentialSnapshot, _fallback_email: Option<&str>) -> Result<(), String> {
        Err("Windows Credential Manager is only supported on Windows".to_string())
    }
    pub fn clear_live_credential() -> Result<(), String> {
        Ok(())
    }
}

pub use win_impl::{
    capture_live_credential, clear_live_credential, dpapi_protect, dpapi_unprotect,
    restore_live_credential,
};
