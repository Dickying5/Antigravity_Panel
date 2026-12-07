//! The hotkey lives on the same blocking Win32 message loop even after rebinding.
pub fn default_shortcut() -> String {
    "Alt+A".into()
}

#[cfg(windows)]
mod platform {
    use std::ptr::null_mut;
    use std::sync::{mpsc, OnceLock};
    use tokio::sync::oneshot;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetMessageW, PeekMessageW, PostThreadMessageW, MSG, PM_NOREMOVE, WM_APP, WM_HOTKEY,
    };

    const REBIND: u32 = WM_APP + 1;
    const FIRST_ID: i32 = 1;

    #[derive(PartialEq, Eq)]
    struct Shortcut {
        modifiers: u32,
        key: u32,
        label: String,
    }

    fn parse(value: &str) -> Result<Shortcut, String> {
        let parts = value
            .split('+')
            .map(|part| part.trim().to_ascii_uppercase());
        let mut modifiers = MOD_NOREPEAT;
        let mut names = Vec::new();
        let mut key = None;
        let mut key_name = String::new();
        for part in parts {
            let modifier = match part.as_str() {
                "CTRL" | "CONTROL" => Some(("Ctrl", MOD_CONTROL)),
                "ALT" => Some(("Alt", MOD_ALT)),
                "SHIFT" => Some(("Shift", MOD_SHIFT)),
                "WIN" => Some(("Win", MOD_WIN)),
                _ => None,
            };
            if let Some((name, flag)) = modifier {
                if modifiers & flag != 0 {
                    return Err(format!("{name} appears twice."));
                }
                modifiers |= flag;
                names.push(name);
            } else if key.is_none() {
                key = match part.as_bytes() {
                    [code] if code.is_ascii_uppercase() || code.is_ascii_digit() => {
                        Some(u32::from(*code))
                    }
                    _ => part
                        .strip_prefix('F')
                        .and_then(|n| n.parse::<u32>().ok())
                        .filter(|n| (1..=24).contains(n) && *n != 12)
                        .map(|n| 0x6F + n),
                };
                if key.is_none() {
                    return Err(
                        "Use a letter, digit, or F1–F24 (except F12). Example: Alt+A.".into(),
                    );
                }
                key_name = part;
            } else {
                return Err("Use only one key in addition to modifiers.".into());
            }
        }
        let key = key.filter(|_| modifiers != MOD_NOREPEAT).ok_or_else(|| {
            "Include at least one modifier and one key. Example: Alt+A.".to_string()
        })?;
        names.sort_unstable_by_key(|name| match *name {
            "Ctrl" => 0,
            "Alt" => 1,
            "Shift" => 2,
            _ => 3,
        });
        names.push(&key_name);
        Ok(Shortcut {
            modifiers,
            key,
            label: names.join("+"),
        })
    }

    type Reply = oneshot::Sender<Result<String, String>>;

    struct Worker {
        thread_id: u32,
        requests: mpsc::Sender<(Shortcut, Reply)>,
    }

    static WORKER: OnceLock<Worker> = OnceLock::new();

    fn register(id: i32, shortcut: &Shortcut) -> bool {
        unsafe { RegisterHotKey(null_mut(), id, shortcut.modifiers, shortcut.key) != 0 }
    }

    fn unregister(id: i32) {
        unsafe {
            UnregisterHotKey(null_mut(), id);
        }
    }

    fn rebind(active: &mut Option<(i32, Shortcut)>, next: Shortcut) -> Result<String, String> {
        if let Some((_, current)) = active {
            if current.modifiers == next.modifiers && current.key == next.key {
                return Ok(current.label.clone());
            }
        }
        // Register the new combination before releasing the old one.
        let id = match active {
            Some((current_id, _)) if *current_id == FIRST_ID => FIRST_ID + 1,
            _ => FIRST_ID,
        };
        if !register(id, &next) {
            return Err(format!(
                "{} is already in use or reserved. Choose another shortcut.",
                next.label
            ));
        }
        let label = next.label.clone();
        if let Err(err) = crate::storage::edit_config(|cfg| {
            cfg.settings.panel_hotkey = label.clone();
            Ok(())
        }) {
            unregister(id);
            return Err(err);
        }
        if let Some((old_id, _)) = active.replace((id, next)) {
            unregister(old_id);
        }
        Ok(label)
    }

    pub fn spawn(value: String, on_trigger: impl Fn() + Send + 'static) {
        let (requests, pending) = mpsc::channel::<(Shortcut, Reply)>();
        let (ready, thread_id) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut msg: MSG = unsafe { std::mem::zeroed() };
            // Make the thread's queue available before publishing its ID.
            unsafe {
                PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
            }
            let mut active = parse(&value)
                .ok()
                .filter(|key| register(FIRST_ID, key))
                .map(|key| (FIRST_ID, key));
            if ready.send(unsafe { GetCurrentThreadId() }).is_err() {
                return;
            }
            while unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
                if msg.message == REBIND {
                    while let Ok((next, reply)) = pending.try_recv() {
                        if !reply.is_closed() {
                            let _ = reply.send(rebind(&mut active, next));
                        }
                    }
                } else if msg.message == WM_HOTKEY
                    && active.as_ref().is_some_and(|(id, key)| {
                        // Compare the combo too: an older queued hotkey can reuse the same ID.
                        msg.wParam as i32 == *id
                            && (msg.lParam as u32 >> 16) == key.key
                            && (msg.lParam as u32 & 0xF) == (key.modifiers & 0xF)
                    })
                {
                    on_trigger();
                }
            }
        });
        if let Ok(thread_id) = thread_id.recv() {
            let _ = WORKER.set(Worker {
                thread_id,
                requests,
            });
        }
    }

    pub async fn set(value: String) -> Result<String, String> {
        let next = parse(&value)?;
        let offline = || "Could not reach the global shortcut service.".to_string();
        let worker = WORKER.get().ok_or_else(offline)?;
        let (reply, response) = oneshot::channel();
        worker.requests.send((next, reply)).map_err(|_| offline())?;
        if unsafe { PostThreadMessageW(worker.thread_id, REBIND, 0, 0) } == 0 {
            return Err(offline());
        }
        response.await.map_err(|_| offline())?
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn spawn(_value: String, _on_trigger: impl Fn() + Send + 'static) {}

    pub async fn set(_value: String) -> Result<String, String> {
        Err("Global shortcuts are supported on Windows.".into())
    }
}

pub use platform::{set, spawn};
