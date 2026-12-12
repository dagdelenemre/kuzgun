//! Linux'ta varsayılan tarayıcı: freedesktop .desktop kaydı ve xdg-settings.
//!
//! Paket (deb/rpm) kurulduysa Kuzgun.desktop zaten sistemdedir. AppImage ile çalışıyorsa kullanıcının kendi
//! uygulama klasörüne (~/.local/share/applications) bir kayıt yazılır. Varsayılan yapma kullanıcının isteğiyle,
//! xdg-settings ve xdg-mime ile yapılır (yönetici izni gerekmez).

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Kendi yazdığımız kaydın adı (AppImage için).
const OWN_DESKTOP: &str = "kuzgun.desktop";
const MIME: &str = "x-scheme-handler/http;x-scheme-handler/https;text/html;application/xhtml+xml;";

fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
}

fn data_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = data_home().into_iter().collect();
    let sys = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    v.extend(sys.split(':').filter(|s| !s.is_empty()).map(PathBuf::from));
    v
}

/// Sistemde Kuzgun'u başlatan .desktop dosyasının kimliği (ör. "Kuzgun.desktop").
fn desktop_id() -> Option<String> {
    for d in data_dirs() {
        let Ok(rd) = std::fs::read_dir(d.join("applications")) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if is_ours(&name) {
                return Some(name);
            }
        }
    }
    None
}

pub fn is_ours(desktop_id: &str) -> bool {
    let n = desktop_id.trim().to_ascii_lowercase();
    n.ends_with(".desktop") && n.trim_end_matches(".desktop") == "kuzgun"
}

/// Çalışan program: AppImage içindeyse AppImage dosyasının kendisi.
fn exe() -> Option<String> {
    std::env::var("APPIMAGE")
        .ok()
        .filter(|p| !p.is_empty())
        .or_else(|| std::env::current_exe().ok().map(|p| p.to_string_lossy().into_owned()))
}

pub fn desktop_entry(exe: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Kuzgun\nGenericName=Web Browser\n\
         Comment=Hafif, özelleştirilebilir, gizlilik odaklı tarayıcı\nExec=\"{exe}\" %u\nIcon=kuzgun\n\
         Terminal=false\nCategories=Network;WebBrowser;\nMimeType={MIME}\nStartupWMClass=kuzgun\n"
    )
}

fn own_desktop_path() -> Option<PathBuf> {
    data_home().map(|d| d.join("applications").join(OWN_DESKTOP))
}

fn write_own_desktop(path: &Path, exe: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, desktop_entry(exe))?;
    if let Some(dir) = path.parent() {
        let _ = Command::new("update-desktop-database").arg(dir).status();
    }
    Ok(())
}

/// Kuzgun bir .desktop kaydıyla tanınıyor mu? Yoksa (AppImage) kullanıcı klasörüne yazar.
pub fn register() -> std::io::Result<String> {
    if let Some(id) = desktop_id() {
        return Ok(id);
    }
    let path = own_desktop_path().ok_or_else(|| std::io::Error::other("HOME yok"))?;
    let exe = exe().ok_or_else(|| std::io::Error::other("program yolu bulunamadı"))?;
    write_own_desktop(&path, &exe)?;
    Ok(OWN_DESKTOP.to_string())
}

/// AppImage başka bir yere taşındıysa kendi kaydımızdaki yolu günceller.
pub fn refresh_if_registered() {
    let (Some(path), Some(exe)) = (own_desktop_path(), exe()) else { return };
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    if !text.contains(&format!("Exec=\"{exe}\" %u")) {
        let _ = write_own_desktop(&path, &exe);
    }
}

fn run_out(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !text.is_empty()).then_some(text)
}

/// Bağlantıları açan uygulama. xdg-settings masaüstü ortamı tanımazsa (ör. salt pencere yöneticisi, WSL)
/// hata verir: o zaman https türünün eşlemesine bakılır.
fn xdg_default() -> Option<String> {
    run_out("xdg-settings", &["get", "default-web-browser"])
        .or_else(|| run_out("xdg-mime", &["query", "default", "x-scheme-handler/https"]))
}

#[derive(Serialize)]
pub struct Status {
    pub registered: bool,
    pub is_default: bool,
}

#[tauri::command]
pub fn default_browser_status() -> Status {
    Status { registered: desktop_id().is_some(), is_default: xdg_default().is_some_and(|d| is_ours(&d)) }
}

/// Kaydeder ve Kuzgun'u bağlantılar ile HTML dosyaları için varsayılan yapar.
#[tauri::command]
pub fn default_browser_make() -> Result<(), String> {
    let id = register().map_err(|e| e.to_string())?;
    let ok = Command::new("xdg-settings")
        .args(["set", "default-web-browser", &id])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    // Bazı masaüstlerinde xdg-settings yalnızca tarayıcı ayarını değiştirir: tür eşlemelerini de yaz.
    let _ = Command::new("xdg-mime")
        .args(["default", &id, "x-scheme-handler/http", "x-scheme-handler/https", "text/html"])
        .status();
    if ok || xdg_default().is_some_and(|d| is_ours(&d)) { Ok(()) } else { Err("xdg_settings_failed".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_own_desktop_ids() {
        assert!(is_ours("Kuzgun.desktop"));
        assert!(is_ours("kuzgun.desktop\n"));
        assert!(!is_ours("firefox.desktop"));
        assert!(!is_ours("kuzgun-dev.desktop"));
    }

    #[test]
    fn desktop_entry_handles_links() {
        let e = desktop_entry("/opt/Kuzgun.AppImage");
        assert!(e.contains("Exec=\"/opt/Kuzgun.AppImage\" %u"));
        assert!(e.contains("x-scheme-handler/https"));
        assert!(e.starts_with("[Desktop Entry]"));
    }
}
