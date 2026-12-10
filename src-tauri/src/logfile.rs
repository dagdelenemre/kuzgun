//! Hata günlüğü: <veri>/logs/kuzgun.log. Hata bildirirken eklenebilsin diye.
//!
//! Sürüm derlemesinde konsol olmadığından hata çıktısı (eprintln) bu dosyaya yönlendirilir; çökme de yazılır.
//! Gizlilik: günlüğe ziyaret edilen adresler yazılmaz (ilgili mesajlar adresi içermez ya da gizler).
//! 1 MB'ı geçince bir önceki dosya kuzgun.old.log olarak saklanır.

use std::io::Write;
use std::path::{Path, PathBuf};

const MAX: u64 = 1024 * 1024;

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("logs")
}

pub fn init(data_dir: &Path) {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE, SetStdHandle};

    // Konsoldan ya da yönlendirilmiş çıktıyla çalışıyorsa (geliştirme, testler) dokunma.
    let current = unsafe { GetStdHandle(STD_ERROR_HANDLE) };
    if current.is_ok_and(|h| !h.is_invalid() && !h.0.is_null()) {
        return;
    }
    let d = dir(data_dir);
    if std::fs::create_dir_all(&d).is_err() {
        return;
    }
    let path = d.join("kuzgun.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX) {
        let _ = std::fs::rename(&path, d.join("kuzgun.old.log"));
    }
    let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) else { return };
    let _ = writeln!(
        file,
        "\n=== Kuzgun {} başladı: {} (Windows {}) ===",
        env!("CARGO_PKG_VERSION"),
        now(),
        std::env::consts::ARCH
    );
    // Dosya tanıtıcısı süreç boyunca açık kalır; eprintln artık buraya yazar.
    let h = HANDLE(file.as_raw_handle());
    unsafe {
        let _ = SetStdHandle(STD_ERROR_HANDLE, h);
    }
    std::mem::forget(file);

    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        eprintln!("[kuzgun] ÇÖKME {}: {info}", now());
        prev(info);
    }));
}

fn now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (d, s) = (secs / 86400, secs % 86400);
    // Gün sayısından takvim tarihi (UTC).
    let z = d as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC", s / 3600, (s % 3600) / 60, s % 60)
}

/// Günlük klasörünü Gezgin'de açar.
#[tauri::command]
pub fn open_log_dir(app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let d = crate::browser::call(&app, |b| dir(&b.paths.data_dir))?;
    let _ = std::fs::create_dir_all(&d);
    app.opener().open_path(d.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn timestamp_is_well_formed() {
        let t = super::now();
        assert_eq!(t.len(), 23, "{t}");
        assert!(t.ends_with(" UTC") && t.as_bytes()[4] == b'-' && t.as_bytes()[13] == b':');
    }
}
