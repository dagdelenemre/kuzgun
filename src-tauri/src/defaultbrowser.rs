//! Windows'a tarayıcı olarak kayıt ve varsayılan tarayıcı durumu.
//!
//! Windows 10/11'de bir program kendini sessizce varsayılan yapamaz: kayıt (HKCU, yönetici izni gerekmez) yapılır,
//! ardından Ayarlar → Varsayılan uygulamalar → Kuzgun sayfası açılır ve kullanıcı "Varsayılan olarak ayarla"ya basar.
//! Kaldırırken bu anahtarlar kurulum kaldırıcısı tarafından silinir (src-tauri/windows/hooks.nsh).

use serde::Serialize;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

pub const APP: &str = "Kuzgun";
pub const URL_PROGID: &str = "KuzgunURL";
pub const HTML_PROGID: &str = "KuzgunHTML";
const CLIENT_KEY: &str = r"Software\Clients\StartMenuInternet\Kuzgun";
const FILE_TYPES: &[&str] = &[".htm", ".html", ".shtml", ".xht", ".xhtml", ".svg"];

/// (anahtar, değer adı — boşsa varsayılan, veri). Kök HKCU'dan sonraki yollar.
pub fn entries(exe: &str) -> Vec<(String, String, String)> {
    let icon = format!("{exe},0");
    let open_arg = format!("\"{exe}\" \"%1\"");
    let mut e: Vec<(String, String, String)> = Vec::new();
    let mut put = |k: &str, n: &str, v: &str| e.push((k.to_string(), n.to_string(), v.to_string()));
    for (progid, label) in [(URL_PROGID, "Kuzgun URL"), (HTML_PROGID, "Kuzgun HTML Belgesi")] {
        let base = format!(r"Software\Classes\{progid}");
        put(&base, "", label);
        put(&base, "FriendlyTypeName", label);
        put(&format!(r"{base}\Application"), "ApplicationName", APP);
        put(&format!(r"{base}\Application"), "ApplicationIcon", &icon);
        put(&format!(r"{base}\Application"), "ApplicationDescription", "Kuzgun tarayıcı");
        put(&format!(r"{base}\DefaultIcon"), "", &icon);
        put(&format!(r"{base}\shell\open\command"), "", &open_arg);
    }
    put(CLIENT_KEY, "", APP);
    put(&format!(r"{CLIENT_KEY}\DefaultIcon"), "", &icon);
    put(&format!(r"{CLIENT_KEY}\shell\open\command"), "", &format!("\"{exe}\""));
    let caps = format!(r"{CLIENT_KEY}\Capabilities");
    put(&caps, "ApplicationName", APP);
    put(&caps, "ApplicationIcon", &icon);
    put(&caps, "ApplicationDescription", "Hafif, özelleştirilebilir, gizlilik odaklı tarayıcı");
    put(&format!(r"{caps}\StartMenu"), "StartMenuInternet", APP);
    for scheme in ["http", "https"] {
        put(&format!(r"{caps}\URLAssociations"), scheme, URL_PROGID);
    }
    for ext in FILE_TYPES {
        put(&format!(r"{caps}\FileAssociations"), ext, HTML_PROGID);
    }
    put(r"Software\RegisteredApplications", APP, &caps);
    e
}

fn write_under(root: &RegKey, prefix: &str, list: &[(String, String, String)]) -> std::io::Result<()> {
    for (key, name, value) in list {
        let path = if prefix.is_empty() { key.clone() } else { format!(r"{prefix}\{key}") };
        let (k, _) = root.create_subkey(&path)?;
        k.set_value(name, value)?;
    }
    Ok(())
}

/// Kuzgun'u bu kullanıcı için tarayıcı olarak kaydeder (yönetici izni gerekmez).
pub fn register() -> std::io::Result<()> {
    let exe = std::env::current_exe()?.to_string_lossy().into_owned();
    write_under(&RegKey::predef(HKEY_CURRENT_USER), "", &entries(&exe))?;
    notify_shell();
    Ok(())
}

/// Kayıt varsa ve program başka bir klasöre taşındıysa yolları günceller.
pub fn refresh_if_registered() {
    if !is_registered() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let want = format!("\"{}\"", exe.to_string_lossy());
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let current: Option<String> =
        hkcu.open_subkey(format!(r"{CLIENT_KEY}\shell\open\command")).ok().and_then(|k| k.get_value("").ok());
    if current.as_deref() != Some(want.as_str()) {
        let _ = register();
    }
}

pub fn is_registered() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Software\RegisteredApplications", KEY_READ)
        .and_then(|k| k.get_value::<String, _>(APP))
        .is_ok()
}

/// https bağlantılarını Windows şu an Kuzgun'la mı açıyor?
pub fn is_default() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let read = |path: &str| -> Option<String> {
        hkcu.open_subkey_with_flags(path, KEY_READ)
            .ok()?
            .get_value::<String, _>("ProgId")
            .ok()
            .filter(|p| !p.is_empty())
    };
    effective_progid(read).is_some_and(|p| p.eq_ignore_ascii_case(URL_PROGID))
}

/// Windows'un geçerli saydığı seçim. Yeni Windows 11 sürümleri seçimi `UserChoiceLatest\ProgId` alt anahtarında
/// tutar; eski `UserChoice` değeri o zaman eskimiş kalabilir (ör. önceki tarayıcı). Sıra: en yeni → en eski.
pub fn effective_progid(read: impl Fn(&str) -> Option<String>) -> Option<String> {
    let base = r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https";
    read(&format!(r"{base}\UserChoiceLatest\ProgId"))
        .or_else(|| read(&format!(r"{base}\UserChoiceLatest")))
        .or_else(|| read(&format!(r"{base}\UserChoice")))
}

fn notify_shell() {
    use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

#[derive(Serialize)]
pub struct Status {
    pub registered: bool,
    pub is_default: bool,
}

#[tauri::command]
pub fn default_browser_status() -> Status {
    Status { registered: is_registered(), is_default: is_default() }
}

/// Kaydeder ve Windows Ayarlar'da Kuzgun'un varsayılan uygulama sayfasını açar.
#[tauri::command]
pub fn default_browser_make(app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    register().map_err(|e| e.to_string())?;
    app.opener()
        .open_url(format!("ms-settings:defaultapps?registeredAppUser={APP}"), None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_covers_web_schemes_and_files() {
        let e = entries(r"C:\Program Files\Kuzgun\kuzgun.exe");
        let has = |k: &str, n: &str, v: &str| e.iter().any(|(a, b, c)| a == k && b == n && c == v);
        let caps = r"Software\Clients\StartMenuInternet\Kuzgun\Capabilities";
        assert!(has(&format!(r"{caps}\URLAssociations"), "https", URL_PROGID));
        assert!(has(&format!(r"{caps}\URLAssociations"), "http", URL_PROGID));
        assert!(has(&format!(r"{caps}\FileAssociations"), ".html", HTML_PROGID));
        assert!(has(r"Software\RegisteredApplications", APP, caps));
        assert!(has(
            r"Software\Classes\KuzgunURL\shell\open\command",
            "",
            r#""C:\Program Files\Kuzgun\kuzgun.exe" "%1""#
        ));
    }

    #[test]
    fn newest_windows_choice_wins_over_stale_legacy_value() {
        use std::collections::HashMap;
        let base = r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https";
        // Gerçek bir makinede görülen durum: yeni anahtar Kuzgun, eski değer hâlâ önceki tarayıcı.
        let reg: HashMap<String, String> = [
            (format!(r"{base}\UserChoiceLatest\ProgId"), "KuzgunURL".to_string()),
            (format!(r"{base}\UserChoice"), "FirefoxURL-F0DC299D809B9700".to_string()),
        ]
        .into();
        assert_eq!(effective_progid(|p| reg.get(p).cloned()).as_deref(), Some("KuzgunURL"));
        // Eski Windows: yalnızca UserChoice.
        let old: HashMap<String, String> = [(format!(r"{base}\UserChoice"), "KuzgunURL".to_string())].into();
        assert_eq!(effective_progid(|p| old.get(p).cloned()).as_deref(), Some("KuzgunURL"));
    }

    #[test]
    fn entries_can_be_written_and_read_back() {
        // Gerçek kayıt konumlarına dokunmadan, geçici bir test anahtarına yazıp siler.
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let prefix = format!(r"Software\KuzgunTest-{}", std::process::id());
        let list = entries(r"C:\x\kuzgun.exe");
        write_under(&hkcu, &prefix, &list).unwrap();
        let v: String = hkcu
            .open_subkey(format!(r"{prefix}\Software\Clients\StartMenuInternet\Kuzgun\Capabilities\URLAssociations"))
            .unwrap()
            .get_value("https")
            .unwrap();
        hkcu.delete_subkey_all(&prefix).unwrap();
        assert_eq!(v, URL_PROGID);
    }
}

#[cfg(test)]
mod machine {
    /// Elle çalıştırılır (cargo test -- --ignored): bu makinedeki gerçek durumu yazdırır, hiçbir şey değiştirmez.
    #[test]
    #[ignore]
    fn print_this_machine_status() {
        println!("registered={} is_default={}", super::is_registered(), super::is_default());
    }
}
