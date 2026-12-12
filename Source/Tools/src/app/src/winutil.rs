use std::sync::OnceLock;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK};

static MUTEX: OnceLock<usize> = OnceLock::new();

pub fn acquire_single_instance() -> bool {
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 1, to_wide("Local\\TgBotBridge_SingleInstance").as_ptr());
        if handle.is_null() {
            return true;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return false;
        }
        let _ = MUTEX.set(handle as usize);
        true
    }
}

pub fn message_box(title: &str, text: &str, error: bool) {
    unsafe {
        let icon = if error { MB_ICONERROR } else { MB_ICONINFORMATION };
        MessageBoxW(
            std::ptr::null_mut(),
            to_wide(text).as_ptr(),
            to_wide(title).as_ptr(),
            MB_OK | icon,
        );
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[allow(dead_code)]
fn _h(_: HANDLE) {}
