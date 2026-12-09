//! Kabuk (Svelte) tarafından çağrılan komutlar. İçerik sekmelerinin bunlara erişimi yoktur.

use crate::browser::{self, Snapshot, TabInfo, Workspace};
use crate::config::{self, Config};
use crate::store::{Bookmark, HistoryEntry, ImportResult, Store, Suggestion};
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;
use windows::Win32::Foundation::RECT;

type R<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

// ───────────── durum / config ─────────────

#[tauri::command]
pub fn get_snapshot(app: AppHandle) -> R<Snapshot> {
    browser::call(&app, |b| b.snapshot())
}

#[tauri::command]
pub fn get_config(app: AppHandle) -> R<Config> {
    browser::call(&app, |b| b.config.clone())
}

#[tauri::command]
pub fn config_set(app: AppHandle, path: String, value: serde_json::Value) -> R<()> {
    browser::call(&app, move |b| -> R<()> {
        let file = b.paths.config_file();
        config::set_value(&file, &path, &value)?;
        let text = std::fs::read_to_string(&file).map_err(err)?;
        b.apply_config(config::parse(&text)?);
        Ok(())
    })?
}

#[tauri::command]
pub fn config_open_file(app: AppHandle) -> R<()> {
    let file = browser::call(&app, |b| b.paths.config_file())?;
    app.opener().open_path(file.to_string_lossy(), None::<&str>).map_err(err)
}

#[tauri::command]
pub fn open_data_dir(app: AppHandle) -> R<()> {
    let dir = browser::call(&app, |b| b.paths.config_dir.clone())?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(err)
}

fn safe_theme_name(name: &str) -> Option<String> {
    let ok = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| name.to_string())
}

#[tauri::command]
pub fn read_user_theme(app: AppHandle, name: String) -> R<Option<String>> {
    let Some(name) = safe_theme_name(&name) else { return Ok(None) };
    let dir = browser::call(&app, |b| b.paths.themes_dir())?;
    Ok(std::fs::read_to_string(dir.join(format!("{name}.css"))).ok())
}

#[tauri::command]
pub fn list_user_themes(app: AppHandle) -> R<Vec<String>> {
    let dir = browser::call(&app, |b| b.paths.themes_dir())?;
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "css"))
                .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
                .filter_map(|n| safe_theme_name(&n))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    Ok(out)
}

#[tauri::command]
pub fn apply_backdrop(app: AppHandle, kind: String) -> R<()> {
    let win = app.get_window("main").ok_or("pencere yok")?;
    crate::apply_backdrop(&win, &kind);
    Ok(())
}

#[tauri::command]
pub fn memory_stats(app: AppHandle) -> R<serde_json::Value> {
    browser::call(&app, |b| b.memory_stats())
}

// ───────────── sekmeler ─────────────

#[tauri::command]
pub fn tab_create(
    app: AppHandle,
    url: Option<String>,
    workspace: Option<String>,
    activate: bool,
    after_active: bool,
) -> R<TabInfo> {
    browser::call(&app, move |b| b.create_tab(url, workspace, activate, after_active))
}

#[tauri::command]
pub fn tab_close(app: AppHandle, id: u64) -> R<()> {
    browser::call(&app, move |b| b.close_tab(id))
}

#[tauri::command]
pub fn tab_reopen(app: AppHandle) -> R<()> {
    browser::call(&app, |b| b.reopen_closed())
}

#[tauri::command]
pub fn tab_activate(app: AppHandle, id: u64) -> R<()> {
    browser::call(&app, move |b| b.activate(id))
}

#[tauri::command]
pub fn tab_navigate(app: AppHandle, id: u64, url: String) -> R<()> {
    browser::call(&app, move |b| b.navigate(id, url))
}

#[tauri::command]
pub fn tab_back(app: AppHandle, id: u64) -> R<()> {
    browser::call(&app, move |b| b.with_view(id, |v| v.back()))
}

#[tauri::command]
pub fn tab_forward(app: AppHandle, id: u64) -> R<()> {
    browser::call(&app, move |b| b.with_view(id, |v| v.forward()))
}

#[tauri::command]
pub fn tab_reload(app: AppHandle, id: u64, hard: bool) -> R<()> {
    browser::call(&app, move |b| b.reload(id, hard))
}

#[tauri::command]
pub fn tab_stop(app: AppHandle, id: u64) -> R<()> {
    browser::call(&app, move |b| b.with_view(id, |v| v.stop()))
}

#[tauri::command]
pub fn tab_move(app: AppHandle, id: u64, index: usize) -> R<()> {
    browser::call(&app, move |b| b.move_tab(id, index))
}

#[tauri::command]
pub fn tab_pin(app: AppHandle, id: u64, pinned: bool) -> R<()> {
    browser::call(&app, move |b| b.set_pinned(id, pinned))
}

#[tauri::command]
pub fn tab_mute(app: AppHandle, id: u64, muted: bool) -> R<()> {
    browser::call(&app, move |b| b.set_muted(id, muted))
}

#[tauri::command]
pub fn tab_duplicate(app: AppHandle, id: u64) -> R<Option<TabInfo>> {
    browser::call(&app, move |b| b.duplicate(id))
}

#[tauri::command]
pub fn tab_devtools(app: AppHandle, id: u64) -> R<()> {
    browser::call(&app, move |b| b.with_view(id, |v| v.devtools()))
}

#[tauri::command]
pub fn tab_zoom(app: AppHandle, id: u64, delta: Option<f64>) -> R<()> {
    browser::call(&app, move |b| b.with_view(id, |v| v.zoom(delta)))
}

#[tauri::command]
pub fn tab_suspend(app: AppHandle, id: u64) -> R<()> {
    browser::call(&app, move |b| b.suspend_now(id))
}

// ───────────── çalışma alanları ─────────────

#[tauri::command]
pub fn workspace_create(app: AppHandle, name: String, color: String, icon: String) -> R<Workspace> {
    browser::call(&app, move |b| b.create_workspace(name, color, icon))
}

#[tauri::command]
pub fn workspace_update(app: AppHandle, ws: Workspace) -> R<()> {
    browser::call(&app, move |b| b.update_workspace(ws))
}

#[tauri::command]
pub fn workspace_delete(app: AppHandle, id: String) -> R<()> {
    browser::call(&app, move |b| b.delete_workspace(&id))
}

#[tauri::command]
pub fn workspace_activate(app: AppHandle, id: String) -> R<()> {
    browser::call(&app, move |b| b.activate_workspace(&id))
}

// ───────────── yerleşim / odak / katman ─────────────

/// Kabuk, içerik kutusunun konumunu CSS pikseliyle bildirir; fiziksel piksele çeviririz.
#[tauri::command]
pub fn set_content_bounds(app: AppHandle, x: f64, y: f64, width: f64, height: f64) -> R<()> {
    let scale = app.get_window("main").and_then(|w| w.scale_factor().ok()).unwrap_or(1.0);
    let r = RECT {
        left: (x * scale).round() as i32,
        top: (y * scale).round() as i32,
        right: ((x + width) * scale).round() as i32,
        bottom: ((y + height) * scale).round() as i32,
    };
    browser::call(&app, move |b| b.set_content_bounds(r))
}

fn focus_shell_webview(app: &AppHandle) {
    if let Some(s) = app.get_webview("shell") {
        let _ = s.set_focus();
    }
}

#[tauri::command]
pub fn focus_content(app: AppHandle) -> R<()> {
    let has_view = browser::call(&app, |b| {
        b.focus_content();
        b.snapshot_active_is_web()
    })?;
    if !has_view {
        focus_shell_webview(&app);
    }
    Ok(())
}

#[tauri::command]
pub fn focus_shell(app: AppHandle) -> R<()> {
    focus_shell_webview(&app);
    Ok(())
}

/// Aktif sayfanın anlık görüntüsü (kabuk, açılır öğe gösterirken arkada çizer).
#[tauri::command]
pub async fn content_capture(app: AppHandle) -> R<Option<String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    browser::call(&app, move |b| {
        b.capture_active(Box::new(move |data| {
            let _ = tx.send(data);
        }))
    })?;
    Ok(rx.recv_timeout(std::time::Duration::from_millis(1500)).ok().flatten())
}

/// true: içerik penceresini gizle (kabuk üstüne çizebilsin). false: geri göster.
#[tauri::command]
pub fn content_set_frozen(app: AppHandle, frozen: bool) -> R<()> {
    browser::call(&app, move |b| b.set_frozen(frozen))
}

// ───────────── ağ / gizlilik ─────────────

#[tauri::command]
pub fn workspace_set_network(app: AppHandle, id: String, mode: String) -> R<()> {
    browser::call(&app, move |b| b.set_network(&id, &mode))
}

#[tauri::command]
pub fn workspace_set_ephemeral(app: AppHandle, id: String, ephemeral: bool) -> R<()> {
    browser::call(&app, move |b| b.set_ephemeral(&id, ephemeral))
}

#[tauri::command]
pub fn tor_new_identity(id: String) -> R<()> {
    crate::net::get().new_tor_identity(&id);
    Ok(())
}

#[tauri::command]
pub fn net_status() -> R<serde_json::Value> {
    let n = crate::net::get();
    Ok(serde_json::json!({ "tor": n.tor.status(), "wg": n.wg.status() }))
}

/// Sayfanın sitesini engelleyici istisna listesine ekler / çıkarır. Yeni durumda istisnaysa true.
#[tauri::command]
pub fn adblock_toggle_site(app: AppHandle, url: String) -> R<bool> {
    let host = url
        .split_once("://")
        .map(|(_, r)| r)
        .unwrap_or(&url)
        .split(['/', '?', '#', ':'])
        .next()
        .unwrap_or("")
        .trim_start_matches("www.")
        .to_string();
    if host.is_empty() {
        return Err("geçersiz adres".into());
    }
    browser::call(&app, move |b| -> R<bool> {
        let file = b.paths.config_file();
        let now = config::toggle_list_value(&file, "privacy.adblock_allowlist", &host)?;
        let text = std::fs::read_to_string(&file).map_err(err)?;
        b.apply_config(config::parse(&text)?);
        Ok(now)
    })?
}

#[tauri::command]
pub fn adblock_update(app: AppHandle) -> R<()> {
    browser::call(&app, |b| crate::adblock::update(&b.app, b.paths.adblock_dir(), b.config.privacy.adblock_lists.clone()))
}

// ───────────── siber araçlar ─────────────

#[tauri::command]
pub async fn cdp_call(app: AppHandle, tab: u64, method: String, params: Option<String>) -> R<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let params = params.unwrap_or_else(|| "{}".into());
    browser::call(&app, move |b| {
        b.cdp_call(
            tab,
            &method,
            &params,
            Box::new(move |r| {
                let _ = tx.send(r);
            }),
        )
    })?;
    rx.recv_timeout(std::time::Duration::from_secs(20)).map_err(|_| "CDP zaman aşımı".to_string())?
}

#[tauri::command]
pub fn cdp_subscribe(app: AppHandle, tab: u64, events: Vec<String>, enables: Vec<String>) -> R<()> {
    browser::call(&app, move |b| b.cdp_subscribe(tab, events, enables))
}

#[tauri::command]
pub fn cdp_unsubscribe(app: AppHandle, tab: u64) -> R<()> {
    browser::call(&app, move |b| b.cdp_unsubscribe(tab))
}

#[tauri::command]
pub fn header_rules_get() -> R<Vec<crate::tools::HeaderRule>> {
    Ok(crate::tools::rules())
}

#[tauri::command]
pub fn header_rules_set(app: AppHandle, rules: Vec<crate::tools::HeaderRule>) -> R<()> {
    crate::tools::set_rules(rules)?;
    browser::call(&app, |b| b.refresh_filters())
}

#[tauri::command]
pub fn workspace_set_proxy(app: AppHandle, id: String, url: String, trust: bool) -> R<()> {
    browser::call(&app, move |b| b.set_ws_proxy(&id, url, trust))
}

/// İsteği verilen (yoksa aktif) çalışma alanının ağ yolundan yeniden gönderir.
#[tauri::command]
pub async fn repeater_send(
    app: AppHandle,
    workspace: Option<String>,
    request: crate::tools::RepeatRequest,
) -> R<crate::tools::RepeatResponse> {
    let port = browser::call(&app, move |b| {
        let ws = workspace.unwrap_or_else(|| b.active_workspace());
        b.ensure_net(&ws).map_err(|e| e.to_string())
    })??;
    crate::tools::repeat(port, request).await
}

// ───────────── geçmiş / yer imleri ─────────────

fn store(app: &AppHandle) -> tauri::State<'_, Store> {
    app.state::<Store>()
}

#[tauri::command]
pub async fn suggest(app: AppHandle, query: String, limit: Option<i64>) -> R<Vec<Suggestion>> {
    store(&app).suggest(&query, limit.unwrap_or(8)).map_err(err)
}

#[tauri::command]
pub async fn history_list(app: AppHandle, query: String, offset: i64, limit: i64) -> R<Vec<HistoryEntry>> {
    store(&app).history(&query, offset, limit).map_err(err)
}

#[tauri::command]
pub async fn history_delete(app: AppHandle, id: i64) -> R<()> {
    store(&app).history_delete(id).map_err(err)
}

#[tauri::command]
pub async fn history_clear(app: AppHandle) -> R<()> {
    store(&app).history_clear().map_err(err)
}

#[tauri::command]
pub async fn bookmark_list(app: AppHandle, query: String) -> R<Vec<Bookmark>> {
    store(&app).bookmarks(&query).map_err(err)
}

#[tauri::command]
pub async fn bookmark_add(app: AppHandle, url: String, title: String, folder: Option<String>) -> R<()> {
    store(&app).bookmark_add(&url, &title, folder.as_deref().unwrap_or("")).map_err(err)
}

#[tauri::command]
pub async fn bookmark_remove(app: AppHandle, id: Option<i64>, url: Option<String>) -> R<()> {
    let s = store(&app);
    match (id, url) {
        (Some(id), _) => s.bookmark_remove(id),
        (None, Some(u)) => s.bookmark_remove_url(&u),
        _ => Ok(()),
    }
    .map_err(err)
}

#[tauri::command]
pub async fn bookmark_is(app: AppHandle, url: String) -> R<bool> {
    Ok(store(&app).is_bookmarked(&url))
}

#[tauri::command]
pub async fn brave_profiles() -> R<Vec<(String, String)>> {
    Ok(crate::store::brave_user_data().map(|d| crate::store::brave_profiles(&d)).unwrap_or_default())
}

#[tauri::command]
pub async fn import_brave(app: AppHandle, profile: Option<String>) -> R<ImportResult> {
    let dir = crate::store::brave_user_data().ok_or("Brave kurulu değil ya da veri klasörü bulunamadı")?;
    let profile = profile.unwrap_or_else(|| "Default".into());
    let tmp = app.path().app_local_data_dir().map_err(err)?;
    std::fs::create_dir_all(&tmp).map_err(err)?;
    store(&app).import_brave(&dir, &profile, &tmp)
}
