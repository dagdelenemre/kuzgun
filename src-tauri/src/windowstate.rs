//! Pencere durumu: ilk açılışta büyütülmüş (tam ekran pencere); sonra son bırakılan hâl hatırlanır.
//! Windows'un pencere yerleşimi (GetWindowPlacement / SetWindowPlacement) kullanılır: büyütülmüşken bile
//! "normal" konum ayrıca tutulur, "geri al" oraya döner. <veri>/window.json içinde saklanır.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
#[cfg(windows)]
use windows::Win32::Foundation::{HWND, RECT};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromRect};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowPlacement, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED, SW_SHOWNORMAL, SetWindowPlacement, WINDOWPLACEMENT,
    WPF_RESTORETOMAXIMIZED,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WinState {
    pub maximized: bool,
    /// Büyütülmemiş hâlin dış dikdörtgeni (Windows çalışma alanı koordinatları).
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl WinState {
    fn sane(&self) -> bool {
        self.right - self.left >= 400 && self.bottom - self.top >= 300
    }
}

static CURRENT: Mutex<Option<(PathBuf, WinState, bool)>> = Mutex::new(None);

pub fn load(data_dir: &Path) -> Option<WinState> {
    let s: WinState = serde_json::from_str(&std::fs::read_to_string(data_dir.join("window.json")).ok()?).ok()?;
    s.sane().then_some(s)
}

#[cfg(windows)]
fn placement(hwnd: HWND) -> Option<WINDOWPLACEMENT> {
    let mut wp = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe { GetWindowPlacement(hwnd, &mut wp) }.ok().map(|_| wp)
}

/// Pencereyi kayıtlı hâliyle gösterir. Kayıt yoksa (ilk açılış) büyütülmüş açar.
/// Kayıtlı konum hiçbir ekranda değilse (ör. ikinci monitör çıkarıldı) normal konum Windows'a bırakılır.
/// Dönüş: pencere büyütülmüş mü açıldı.
#[cfg(windows)]
pub fn show(hwnd: HWND, saved: Option<WinState>) -> bool {
    let maximized = saved.is_none_or(|s| s.maximized);
    let Some(mut wp) = placement(hwnd) else { return maximized };
    if let Some(s) = saved {
        let rc = RECT { left: s.left, top: s.top, right: s.right, bottom: s.bottom };
        if !unsafe { MonitorFromRect(&rc, MONITOR_DEFAULTTONULL) }.is_invalid() {
            wp.rcNormalPosition = rc;
        }
    }
    wp.showCmd = if maximized { SW_SHOWMAXIMIZED.0 as u32 } else { SW_SHOWNORMAL.0 as u32 };
    unsafe {
        let _ = SetWindowPlacement(hwnd, &wp);
    }
    maximized
}

/// Linux: Tauri'nin pencere işlevleriyle. Wayland'de pencere konumu okunamaz/verilemez; boyut yine hatırlanır.
#[cfg(not(windows))]
pub fn show(win: &tauri::Window, saved: Option<WinState>) -> bool {
    let maximized = saved.is_none_or(|s| s.maximized);
    if let Some(s) = saved {
        let _ = win.set_size(tauri::PhysicalSize::new((s.right - s.left) as u32, (s.bottom - s.top) as u32));
        if s.left != 0 || s.top != 0 {
            let _ = win.set_position(tauri::PhysicalPosition::new(s.left, s.top));
        }
    }
    maximized
}

#[cfg(not(windows))]
pub fn update(data_dir: &Path, win: &tauri::Window) {
    if win.is_minimized().unwrap_or(false) {
        return;
    }
    let maximized = win.is_maximized().unwrap_or(false);
    let mut cur = CURRENT.lock().unwrap();
    let s = if maximized {
        // Büyütülmüşken "normal" boyut değişmez: son bilinen normal hâli koru.
        match cur.as_ref() {
            Some(c) => WinState { maximized: true, ..c.1 },
            None => WinState { maximized: true, left: 0, top: 0, right: 1280, bottom: 820 },
        }
    } else {
        let (Ok(p), Ok(sz)) = (win.outer_position(), win.outer_size()) else { return };
        WinState { maximized: false, left: p.x, top: p.y, right: p.x + sz.width as i32, bottom: p.y + sz.height as i32 }
    };
    if !s.sane() {
        return;
    }
    let dirty = cur.as_ref().map(|c| c.1) != Some(s) || cur.as_ref().is_some_and(|c| c.2);
    *cur = Some((data_dir.to_path_buf(), s, dirty));
}

/// Pencere taşındığında/boyutlandığında çağrılır; diske yazma `flush` ile yapılır.
#[cfg(windows)]
pub fn update(data_dir: &Path, hwnd: HWND) {
    let Some(wp) = placement(hwnd) else { return };
    let maximized = if wp.showCmd == SW_SHOWMINIMIZED.0 as u32 {
        (wp.flags & WPF_RESTORETOMAXIMIZED) == WPF_RESTORETOMAXIMIZED
    } else {
        wp.showCmd == SW_SHOWMAXIMIZED.0 as u32
    };
    let r = wp.rcNormalPosition;
    let s = WinState { maximized, left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    if !s.sane() {
        return;
    }
    let mut cur = CURRENT.lock().unwrap();
    let dirty = cur.as_ref().map(|c| c.1) != Some(s) || cur.as_ref().is_some_and(|c| c.2);
    *cur = Some((data_dir.to_path_buf(), s, dirty));
}

pub fn flush() {
    let mut cur = CURRENT.lock().unwrap();
    if let Some((dir, s, dirty)) = cur.as_mut() {
        if *dirty {
            if let Ok(json) = serde_json::to_string(s) {
                let _ = std::fs::write(dir.join("window.json"), json);
            }
            *dirty = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_corrupt_or_tiny_state() {
        let dir = std::env::temp_dir().join(format!("kuzgun-ws-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(load(&dir).is_none(), "dosya yoksa ilk açılış: büyütülmüş");
        std::fs::write(dir.join("window.json"), "bozuk").unwrap();
        assert!(load(&dir).is_none());
        std::fs::write(dir.join("window.json"), r#"{"maximized":false,"left":10,"top":10,"right":110,"bottom":90}"#)
            .unwrap();
        assert!(load(&dir).is_none());
        std::fs::write(dir.join("window.json"), r#"{"maximized":true,"left":10,"top":20,"right":1010,"bottom":720}"#)
            .unwrap();
        let s = load(&dir).unwrap();
        assert!(s.maximized && s.right - s.left == 1000);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
