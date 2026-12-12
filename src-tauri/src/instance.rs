//! Profil başına tek kopya: aynı veri klasörünü iki Kuzgun aynı anda kullanırsa oturum ve geçmiş dosyaları
//! birbirinin üstüne yazılır, WebView2 ortamları da çakışır. İkinci kopya açık olanı öne getirip çıkar.

use std::path::Path;
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM};
#[cfg(windows)]
use windows::Win32::System::Threading::{
    CreateMutexW, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE,
    SetForegroundWindow, ShowWindow,
};
#[cfg(windows)]
use windows::core::{BOOL, HSTRING, PWSTR};

#[cfg_attr(not(windows), allow(dead_code))]
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// Profil klasörüne özgü kısa kimlik (kilit ve adres kanalı adlarında kullanılır).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn profile_hash(data_dir: &Path) -> u64 {
    fnv(&data_dir.to_string_lossy().to_lowercase())
}

/// Bu profil için kilidi alır. Başka bir kopya tutuyorsa `false`.
/// Linux: profil klasöründeki kilit dosyası (flock). Süreç bitince çekirdek bırakır.
#[cfg(not(windows))]
pub fn acquire(data_dir: &Path) -> bool {
    let _ = std::fs::create_dir_all(data_dir);
    let Ok(f) = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(data_dir.join("kuzgun.lock"))
    else {
        return true;
    };
    match f.try_lock() {
        Ok(()) => {
            // Dosya bilerek açık bırakılır: kilit süreç boyunca tutulur.
            std::mem::forget(f);
            true
        }
        Err(std::fs::TryLockError::WouldBlock) => false,
        Err(_) => true,
    }
}

/// Linux'ta açık kopya penceresini kendisi öne getirir (adres kanalından gelen istekle).
#[cfg(not(windows))]
pub fn allow_foreground() {}

#[cfg(not(windows))]
pub fn focus_existing() {}

#[cfg(windows)]
pub fn acquire(data_dir: &Path) -> bool {
    let name = HSTRING::from(format!("Local\\Kuzgun-{:016x}", profile_hash(data_dir)));
    unsafe {
        match CreateMutexW(None, true, &name) {
            Ok(h) => {
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    let _ = CloseHandle(h);
                    false
                } else {
                    // Tanıtıcı bilerek kapatılmaz: kilit süreç boyunca tutulur, süreç bitince Windows bırakır.
                    let _ = h;
                    true
                }
            }
            Err(_) => true,
        }
    }
}

#[cfg(windows)]
fn exe_of(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]).to_lowercase())
    }
}

#[cfg(windows)]
unsafe extern "system" fn visit(hwnd: HWND, lp: LPARAM) -> BOOL {
    unsafe {
        let me = &*(lp.0 as *const (String, u32));
        if !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) == 0 {
            return true.into();
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != me.1 && exe_of(pid).as_deref() == Some(me.0.as_str()) {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
            return false.into(); // bulundu, dur
        }
        true.into()
    }
}

#[cfg(windows)]
/// Açık olan kopyanın kendi penceresini öne getirebilmesine izin verir.
pub fn allow_foreground() {
    use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
}

#[cfg(windows)]
/// Aynı programın açık penceresini öne getirir.
pub fn focus_existing() {
    let Some(exe) = std::env::current_exe().ok().map(|p| p.to_string_lossy().to_lowercase()) else { return };
    let ctx = (exe, std::process::id());
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&ctx as *const _ as isize));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_acquire_in_same_profile_fails() {
        let dir = std::env::temp_dir().join(format!("kuzgun-inst-{}", std::process::id()));
        assert!(acquire(&dir));
        // Aynı süreçte ikinci CreateMutexW de ERROR_ALREADY_EXISTS döner.
        assert!(!acquire(&dir));
        assert!(acquire(&dir.join("baska")), "farklı profil bağımsız olmalı");
    }
}
