/// The named event also serves as the instance marker: an existing tray
/// process can receive an open request without keeping a window alive.
#[cfg(windows)]
pub(crate) struct Instance(usize);

#[cfg(windows)]
impl Instance {
    pub(crate) fn acquire() -> Option<Self> {
        use std::ptr;
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
        use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent};

        let name: Vec<u16> = "Local\\AntigravityAccountPanelWake\0".encode_utf16().collect();
        unsafe {
            let event = CreateEventW(ptr::null(), 0, 0, name.as_ptr());
            if event.is_null() {
                return None;
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                SetEvent(event);
                CloseHandle(event);
                return None;
            }
            Some(Self(event as usize))
        }
    }

    pub(crate) fn listen(self, wake: impl Fn() + Send + 'static) {
        use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
        use windows_sys::Win32::System::Threading::{WaitForSingleObject, INFINITE};

        std::thread::spawn(move || unsafe {
            let event = self.0 as HANDLE;
            while WaitForSingleObject(event, INFINITE) == WAIT_OBJECT_0 {
                wake();
            }
            CloseHandle(event);
        });
    }
}

#[cfg(not(windows))]
pub(crate) struct Instance;

#[cfg(not(windows))]
impl Instance {
    pub(crate) fn acquire() -> Option<Self> {
        Some(Self)
    }

    pub(crate) fn listen(self, _wake: impl Fn() + Send + 'static) {}
}
