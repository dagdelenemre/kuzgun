//! Reklam ve izleyici engelleyici: Brave'in adblock-rust motoru + EasyList/EasyPrivacy/uBlock listeleri.
//!
//! Motor ana iş parçacığında yaşar (WebView2'nin istek olayları orada gelir). Listeleri indirip derlemek
//! arka planda yapılır; derlenen motor serileştirilip diske yazılır, açılışta saniyenin onda birinde yüklenir.

use adblock::Engine;
use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tauri::AppHandle;
#[cfg(windows)]
use webview2_com::Microsoft::Web::WebView2::Win32::*;

const MAX_AGE: Duration = Duration::from_secs(4 * 24 * 3600);

thread_local! {
    static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
}

fn engine_file(dir: &Path) -> PathBuf {
    dir.join("engine.dat")
}

/// Ana iş parçacığında: serileştirilmiş motoru yükler.
fn install(bytes: &[u8]) -> bool {
    let mut e = Engine::default();
    match e.deserialize(bytes) {
        Ok(()) => {
            ENGINE.with(|c| *c.borrow_mut() = Some(e));
            true
        }
        Err(e) => {
            eprintln!("[kuzgun] adblock motoru yüklenemedi: {e:?}");
            false
        }
    }
}

static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static ALLOW: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

pub fn set_settings(enabled: bool, allowlist: Vec<String>) {
    ENABLED.store(enabled, std::sync::atomic::Ordering::Relaxed);
    *ALLOW.write().unwrap() = allowlist;
}

pub fn enabled() -> bool {
    ENABLED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Sayfa için engelleyici çalışmalı mı? (genel ayar + site istisnası)
pub fn active_for(page_url: &str) -> bool {
    enabled() && !allowlisted(page_url, &ALLOW.read().unwrap())
}

pub fn is_loaded() -> bool {
    ENGINE.with(|c| c.borrow().is_some())
}

/// Açılışta çağrılır: diskteki motoru yükler; yoksa ya da eskiyse listeleri arka planda günceller.
pub fn start(app: &AppHandle, dir: PathBuf, lists: Vec<String>) {
    let _ = std::fs::create_dir_all(&dir);
    let file = engine_file(&dir);
    let fresh = std::fs::metadata(&file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .map(|age| age < MAX_AGE)
        .unwrap_or(false);
    if let Ok(bytes) = std::fs::read(&file) {
        install(&bytes);
    }
    // Linux: WebKit içerik engelleyicisi ayrıca derlenip saklanır; açılışta derlenmiş hâli yüklenir.
    #[cfg(target_os = "linux")]
    crate::webview::load_content_filter(&dir.join("webkit"));
    // Linux: derlenmiş WebKit engelleyicisi yoksa (ilk açılış) listeler bir kez daha işlenir.
    #[cfg(target_os = "linux")]
    let fresh = fresh && std::fs::read_dir(dir.join("webkit")).is_ok_and(|mut d| d.next().is_some());
    if !fresh {
        update(app, dir, lists);
    }
}

/// Listeleri indirir, motoru arka planda derler ve ana iş parçacığına kurar.
pub fn update(app: &AppHandle, dir: PathBuf, lists: Vec<String>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let client = match reqwest::Client::builder().timeout(Duration::from_secs(60)).build() {
            Ok(c) => c,
            Err(_) => return,
        };
        let mut texts = vec![];
        for (i, url) in lists.iter().enumerate() {
            let cache = dir.join(format!("list-{i}.txt"));
            match client.get(url).send().await.and_then(|r| r.error_for_status()) {
                Ok(r) => match r.text().await {
                    Ok(t) => {
                        let _ = std::fs::write(&cache, &t);
                        texts.push(t);
                    }
                    Err(_) => texts.extend(std::fs::read_to_string(&cache).ok()),
                },
                // Ağ yoksa son indirilen kopyayı kullan.
                Err(e) => {
                    eprintln!("[kuzgun] liste indirilemedi ({url}): {e}");
                    texts.extend(std::fs::read_to_string(&cache).ok());
                }
            }
        }
        if texts.is_empty() {
            return;
        }
        let built = tauri::async_runtime::spawn_blocking(move || {
            #[cfg(target_os = "linux")]
            let webkit = content_blocking_json(&texts);
            #[cfg(not(target_os = "linux"))]
            let webkit: Option<Vec<u8>> = None;
            let mut set = FilterSet::new(false);
            for t in texts {
                set.add_filter_list(t, ParseOptions::default());
            }
            (Engine::new_with_filter_set(set).serialize(), webkit)
        })
        .await;
        let Ok((bytes, webkit)) = built else { return };
        let _ = crate::crypto::write_atomic(&engine_file(&dir), &bytes);
        let _ = app.run_on_main_thread(move || {
            install(&bytes);
            #[cfg(target_os = "linux")]
            if let Some(json) = webkit {
                crate::webview::install_content_filter(&dir.join("webkit"), json);
            }
            #[cfg(target_os = "linux")]
            crate::webview::release_free_memory();
            #[cfg(not(target_os = "linux"))]
            let _ = (webkit, dir);
        });
    });
}

/// WebKit içerik engelleyicilerinde derlenebilecek kural sayısının üst sınırı (WebKit'in kendi sınırı).
#[cfg(target_os = "linux")]
const WEBKIT_MAX_RULES: usize = 150_000;

/// Filtre listelerini WebKit içerik engelleyici kurallarına (Safari biçimi JSON) çevirir.
#[cfg(target_os = "linux")]
fn content_blocking_json(texts: &[String]) -> Option<Vec<u8>> {
    let mut set = FilterSet::new(true);
    for t in texts {
        set.add_filter_list(t.clone(), ParseOptions::default());
    }
    let (mut rules, _unsupported) = set.into_content_blocking().ok()?;
    if rules.len() > WEBKIT_MAX_RULES {
        eprintln!("[kuzgun] içerik engelleyici: {} kuraldan ilk {} kullanılıyor", rules.len(), WEBKIT_MAX_RULES);
        rules.truncate(WEBKIT_MAX_RULES);
    }
    serde_json::to_vec(&rules).ok()
}

/// WebView2 istek bağlamı → adblock istek tipi.
#[cfg(windows)]
pub fn request_type(ctx: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
    match ctx {
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "document",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST => "xmlhttprequest",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "fetch",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_CSP_VIOLATION_REPORT => "csp_report",
        _ => "other",
    }
}

fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    host.rsplit_once('@').map(|(_, h)| h).unwrap_or(host).split(':').next().unwrap_or("")
}

/// Sayfa sahibi bu siteyi istisna listesine eklemiş mi? ("example.com" alt alan adlarını da kapsar)
pub fn allowlisted(page_url: &str, allow: &[String]) -> bool {
    let h = host_of(page_url).to_ascii_lowercase();
    allow.iter().any(|a| {
        let a = a.trim().to_ascii_lowercase();
        !a.is_empty() && (h == a || h.ends_with(&format!(".{a}")))
    })
}

/// İsteğin engellenmesi gerekiyor mu? Ana sayfa belgesi hiçbir zaman engellenmez.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn should_block(url: &str, page_url: &str, kind: &str) -> bool {
    if kind == "document" || !(url.starts_with("http://") || url.starts_with("https://") || url.starts_with("ws")) {
        return false;
    }
    ENGINE.with(|c| {
        let b = c.borrow();
        let Some(e) = b.as_ref() else { return false };
        match Request::new(url, page_url, kind, "GET") {
            Ok(req) => e.check_network_request(&req).should_block(),
            Err(_) => false,
        }
    })
}

/// Sayfaya özel gizleme seçicileri (kozmetik filtreler) için enjekte edilecek CSS.
pub fn cosmetic_css(page_url: &str) -> Option<String> {
    ENGINE.with(|c| {
        let b = c.borrow();
        let e = b.as_ref()?;
        let res = e.url_cosmetic_resources(page_url);
        if res.hide_selectors.is_empty() {
            return None;
        }
        let sels: Vec<&str> = res.hide_selectors.iter().map(String::as_str).filter(|s| !s.contains('{')).collect();
        Some(
            sels.chunks(200)
                .map(|c| format!("{}{{display:none!important}}", c.join(",")))
                .collect::<Vec<_>>()
                .join("\n"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_tracker_but_not_page() {
        let mut set = FilterSet::new(false);
        set.add_filter_list(
            "||tracker.example^
@@||tracker.example/allowed.js"
                .to_string(),
            ParseOptions::default(),
        );
        let bytes = Engine::new_with_filter_set(set).serialize();
        assert!(install(&bytes));
        assert!(should_block("https://tracker.example/t.js", "https://news.example/", "script"));
        assert!(!should_block("https://tracker.example/allowed.js", "https://news.example/", "script"));
        assert!(!should_block("https://tracker.example/", "https://tracker.example/", "document"));
        assert!(!should_block("https://cdn.example/app.js", "https://news.example/", "script"));
    }

    #[test]
    fn allowlist_matches_subdomains() {
        let allow = vec!["example.com".to_string()];
        assert!(allowlisted("https://www.example.com/a", &allow));
        assert!(allowlisted("https://example.com", &allow));
        assert!(!allowlisted("https://notexample.com", &allow));
        assert_eq!(host_of("https://user@sub.example.com:8443/x?y"), "sub.example.com");
    }
}
