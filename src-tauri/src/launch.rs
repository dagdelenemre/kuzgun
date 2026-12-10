//! Komut satırından gelen adresler (Windows bir bağlantıyı ya da .html dosyasını Kuzgun'la açtığında).
//!
//! Kuzgun kapalıysa adresler açılışta sekme olarak açılır. Aynı profilde zaten açıksa ikinci kopya adresleri
//! yerel bir isimli kanaldan (named pipe) açık olana iletir ve çıkar.

use std::io::Write;
use std::path::Path;

/// Komut satırı argümanlarını açılabilir adreslere çevirir. Yalnızca http, https ve yerel dosyalar kabul edilir.
pub fn urls_from_args<I: IntoIterator<Item = String>>(args: I) -> Vec<String> {
    args.into_iter().filter_map(|a| to_url(a.trim())).collect()
}

fn to_url(a: &str) -> Option<String> {
    if a.is_empty() || a.starts_with('-') {
        return None;
    }
    let lower = a.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(a.to_string());
    }
    if lower.starts_with("file:///") {
        return Some(a.to_string());
    }
    let p = Path::new(a);
    if p.is_absolute() && p.is_file() {
        return tauri::Url::from_file_path(p).ok().map(|u| u.to_string());
    }
    None
}

pub fn pipe_name(data_dir: &Path) -> String {
    format!(r"\\.\pipe\kuzgun-{:016x}", crate::instance::profile_hash(data_dir))
}

/// Açık olan kopyaya adresleri gönderir. Başarısızsa false.
pub fn send_to_existing(pipe: &str, urls: &[String]) -> bool {
    for _ in 0..20 {
        match std::fs::OpenOptions::new().write(true).open(pipe) {
            Ok(mut f) => {
                let body = urls.join("\n") + "\n";
                return f.write_all(body.as_bytes()).is_ok();
            }
            // ERROR_PIPE_BUSY (231): sunucu bir sonraki bağlantıyı hazırlıyor.
            Err(e) if e.raw_os_error() == Some(231) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(_) => return false,
        }
    }
    false
}

/// Diğer kopyalardan gelen adresleri dinler; her biri yeni sekmede açılır ve pencere öne gelir.
pub fn serve(app: tauri::AppHandle, pipe: String) {
    use tokio::io::AsyncReadExt;
    use tokio::net::windows::named_pipe::ServerOptions;
    tauri::async_runtime::spawn(async move {
        let mut server = match ServerOptions::new().first_pipe_instance(true).reject_remote_clients(true).create(&pipe)
        {
            Ok(s) => s,
            Err(e) => return eprintln!("[kuzgun] adres kanalı açılamadı: {e}"),
        };
        loop {
            if server.connect().await.is_err() {
                continue;
            }
            let mut client = server;
            server = match ServerOptions::new().reject_remote_clients(true).create(&pipe) {
                Ok(s) => s,
                Err(e) => return eprintln!("[kuzgun] adres kanalı yenilenemedi: {e}"),
            };
            let app = app.clone();
            tokio::spawn(async move {
                let mut buf = Vec::new();
                let _ = (&mut client).take(64 * 1024).read_to_end(&mut buf).await;
                let urls = urls_from_args(String::from_utf8_lossy(&buf).lines().map(str::to_string));
                open_urls(&app, urls);
            });
        }
    });
}

pub fn open_urls(app: &tauri::AppHandle, urls: Vec<String>) {
    use tauri::Manager;
    if let Some(w) = app.get_window("main") {
        // Sıra önemli: önce görünür yap, sonra simge durumundan çıkar, sonra öne getir.
        // Pencere Tauri'nin haberi olmadan gizlenmişse Tauri'nin show() çağrısı boşa gider: Windows'a doğrudan sor.
        if let Ok(h) = w.hwnd() {
            use windows::Win32::UI::WindowsAndMessaging::{IsWindowVisible, SW_SHOW, ShowWindow};
            unsafe {
                if !IsWindowVisible(h).as_bool() {
                    let _ = ShowWindow(h, SW_SHOW);
                }
            }
        }
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    if urls.is_empty() {
        return;
    }
    crate::browser::dispatch(app, move |b| {
        for u in urls {
            b.create_tab(Some(u), None, true, false);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_and_file_urls_are_accepted() {
        let exe = std::env::current_exe().unwrap();
        let urls = urls_from_args(
            [
                "https://example.com/a?b=1",
                "HTTP://x.org",
                "--some-flag",
                "javascript:alert(1)",
                "kuzgun:settings",
                "relative/file.html",
                exe.to_str().unwrap(),
            ]
            .map(String::from),
        );
        assert_eq!(urls[0], "https://example.com/a?b=1");
        assert_eq!(urls[1], "HTTP://x.org");
        assert!(urls[2].starts_with("file:///"));
        assert_eq!(urls.len(), 3);
    }

    #[test]
    fn pipe_round_trip() {
        let pipe = format!(r"\\.\pipe\kuzgun-test-{}", std::process::id());
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            use tokio::io::AsyncReadExt;
            let server =
                tokio::net::windows::named_pipe::ServerOptions::new().first_pipe_instance(true).create(&pipe).unwrap();
            let p2 = pipe.clone();
            let sender = std::thread::spawn(move || {
                send_to_existing(&p2, &["https://a.example/".into(), "https://b.example/".into()])
            });
            server.connect().await.unwrap();
            let mut s = server;
            let mut got = String::new();
            s.read_to_string(&mut got).await.unwrap();
            assert!(sender.join().unwrap());
            assert_eq!(urls_from_args(got.lines().map(String::from)), vec!["https://a.example/", "https://b.example/"]);
        });
    }
}
