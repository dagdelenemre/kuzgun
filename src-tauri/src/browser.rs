//! Tarayıcı çekirdeği: çalışma alanları, sekmeler, sekme yaşam döngüsü ve oturum.
//!
//! Tüm durum ana (UI) iş parçacığında, thread_local içinde yaşar; çünkü WebView2 COM nesneleri
//! yalnızca o iş parçacığında kullanılabilir. Diğer iş parçacıkları `dispatch` ile iş gönderir.
//! COM olay işleyicileri `post` kullanır: durum o an meşgulse iş kuyruğa alınır ve dış çağrı
//! bittiğinde çalıştırılır (yeniden giriş/borrow paniklerini önler).

use crate::config::{Config, Paths};
use crate::store::Store;
use crate::webview::{self, Popup, View};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::OnceLock;
use std::sync::mpsc;
use std::thread::ThreadId;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment;
use windows::Win32::Foundation::{HWND, RECT};

pub const NEWTAB: &str = "kuzgun:newtab";

/// "kuzgun:" ile başlayan sayfalar kabukta çizilir; web süreci açmaz.
pub fn is_internal(url: &str) -> bool {
    url.starts_with("kuzgun:")
}
const CLOSED_LIMIT: usize = 30;

// ───────────────────────────── ana iş parçacığı altyapısı ─────────────────────────────

thread_local! {
    static BROWSER: RefCell<Option<Browser>> = const { RefCell::new(None) };
    static PENDING: RefCell<VecDeque<Box<dyn FnOnce(&mut Browser)>>> = RefCell::new(VecDeque::new());
}
static MAIN_THREAD: OnceLock<ThreadId> = OnceLock::new();

fn is_main() -> bool {
    MAIN_THREAD.get() == Some(&std::thread::current().id())
}

pub fn install(b: Browser) {
    let _ = MAIN_THREAD.set(std::thread::current().id());
    BROWSER.with(|c| *c.borrow_mut() = Some(b));
}

/// Ana iş parçacığında, durum serbestse hemen çalıştırır.
pub fn with<R>(f: impl FnOnce(&mut Browser) -> R) -> Option<R> {
    let r = BROWSER.with(|c| {
        let mut g = c.try_borrow_mut().ok()?;
        Some(f(g.as_mut()?))
    });
    if r.is_some() {
        drain();
    }
    r
}

/// COM olaylarından çağrılır: mümkünse hemen, değilse kuyruğa.
pub fn post(f: impl FnOnce(&mut Browser) + 'static) {
    let mut slot = Some(f);
    let ran = BROWSER.with(|c| match c.try_borrow_mut() {
        Ok(mut g) => match g.as_mut() {
            Some(b) => {
                (slot.take().unwrap())(b);
                true
            }
            None => false,
        },
        Err(_) => false,
    });
    if ran {
        drain();
    } else if let Some(f) = slot {
        PENDING.with(|p| p.borrow_mut().push_back(Box::new(f)));
    }
}

fn drain() {
    loop {
        let Some(f) = PENDING.with(|p| p.borrow_mut().pop_front()) else { break };
        let leftover = BROWSER.with(|c| match c.try_borrow_mut() {
            Ok(mut g) => {
                if let Some(b) = g.as_mut() {
                    f(b);
                }
                None
            }
            Err(_) => Some(f),
        });
        if let Some(f) = leftover {
            PENDING.with(|p| p.borrow_mut().push_front(f));
            break;
        }
    }
}

/// Herhangi bir iş parçacığından: ana iş parçacığında çalıştırıp sonucu döndürür.
pub fn call<R: Send + 'static>(
    app: &AppHandle,
    f: impl FnOnce(&mut Browser) -> R + Send + 'static,
) -> Result<R, String> {
    if is_main() {
        return with(f).ok_or_else(|| "tarayıcı meşgul".to_string());
    }
    let (tx, rx) = mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(with(f));
    })
    .map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?.ok_or_else(|| "tarayıcı meşgul".to_string())
}

/// Herhangi bir iş parçacığından ateşle-unut.
pub fn dispatch(app: &AppHandle, f: impl FnOnce(&mut Browser) + Send + 'static) {
    if is_main() {
        post(f);
    } else {
        let _ = app.run_on_main_thread(move || post(f));
    }
}

// ─────────────────────────────────── veri modeli ───────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub color: String,
    pub icon: String,
    /// direct | antidpi | tor | wireguard | proxy ("" = config'teki varsayılan)
    #[serde(default)]
    pub network: String,
    /// Geçici alan: geçmiş tutulmaz, sekmeleri hatırlanmaz, verisi her açılışta silinir.
    #[serde(default)]
    pub ephemeral: bool,
    /// Alana özel harici proxy (Burp/ZAP); boşsa config'teki network.upstream_proxy.
    #[serde(default)]
    pub proxy_url: String,
    /// Proxy modunda araya giren proxy'nin TLS sertifikasını kabul et.
    #[serde(default)]
    pub trust_proxy_cert: bool,
}

/// Araç panelinin bir sekmede istediği CDP abonelikleri (webview yeniden oluşunca tekrar uygulanır).
#[derive(Clone, Default)]
struct CdpSub {
    events: Vec<String>,
    enables: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabInfo {
    pub id: u64,
    pub workspace: String,
    pub url: String,
    pub title: String,
    pub favicon: Option<String>,
    pub loading: bool,
    pub can_back: bool,
    pub can_forward: bool,
    pub state: &'static str,
    pub pinned: bool,
    pub audible: bool,
    pub muted: bool,
    /// Bu sayfada engellenen istek sayısı.
    pub blocked: u32,
}

pub struct Tab {
    pub info: TabInfo,
    pub view: Option<View>,
    pub creating: bool,
    pub suspended: bool,
    pub hidden_since: Option<Instant>,
    /// window.open ile açıldıysa: WebView2'ye yeni pencereyi verene kadar bekleyen istek.
    pub popup: Option<Popup>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    workspaces: Vec<Workspace>,
    active_workspace: String,
    tabs: Vec<TabInfo>,
    order: HashMap<String, Vec<u64>>,
    active: HashMap<String, Option<u64>>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Session {
    active_workspace: String,
    workspaces: Vec<Workspace>,
    tabs: Vec<SavedTab>,
    order: HashMap<String, Vec<u64>>,
    active: HashMap<String, Option<u64>>,
    next_id: u64,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SavedTab {
    id: u64,
    workspace: String,
    url: String,
    title: String,
    favicon: Option<String>,
    pinned: bool,
}

struct ClosedTab {
    workspace: String,
    url: String,
    index: usize,
    pinned: bool,
}

enum EnvSlot {
    Pending(Vec<u64>),
    Ready(ICoreWebView2Environment),
}

pub struct Browser {
    pub app: AppHandle,
    pub paths: Paths,
    pub config: Config,
    main_hwnd: HWND,
    host: HWND,
    /// İçerik alanı, ana pencerenin istemci alanına göre fiziksel piksel.
    bounds: RECT,
    host_visible: bool,
    fullscreen: bool,
    minimized: bool,
    /// Kabuk açılır öğe gösterirken içerik penceresi gizlenir (yerine anlık görüntü çizilir).
    frozen: bool,
    workspaces: Vec<Workspace>,
    active_ws: String,
    tabs: HashMap<u64, Tab>,
    order: HashMap<String, Vec<u64>>,
    active: HashMap<String, Option<u64>>,
    envs: HashMap<String, EnvSlot>,
    closed: Vec<ClosedTab>,
    next_id: u64,
    dirty: bool,
    /// Parmak izi gürültüsü için alan başına oturum tohumu.
    fp_seeds: HashMap<String, u32>,
    last_blocked_emit: HashMap<u64, Instant>,
    cdp_subs: HashMap<u64, CdpSub>,
}

impl Browser {
    pub fn new(app: AppHandle, paths: Paths, config: Config, main_hwnd: HWND, host: HWND) -> Self {
        let mut b = Browser {
            app,
            paths,
            config,
            main_hwnd,
            host,
            bounds: RECT::default(),
            host_visible: false,
            fullscreen: false,
            minimized: false,
            frozen: false,
            workspaces: vec![],
            active_ws: String::new(),
            tabs: HashMap::new(),
            order: HashMap::new(),
            active: HashMap::new(),
            envs: HashMap::new(),
            closed: vec![],
            next_id: 1,
            dirty: false,
            fp_seeds: HashMap::new(),
            last_blocked_emit: HashMap::new(),
            cdp_subs: HashMap::new(),
        };
        b.restore();
        b
    }

    // ───────────── yardımcılar ─────────────

    fn workspace(&self, id: &str) -> Option<&Workspace> {
        self.workspaces.iter().find(|w| w.id == id)
    }

    fn mode_of(&self, ws: &str) -> crate::net::Mode {
        let m = self.workspace(ws).map(|w| w.network.as_str()).unwrap_or("");
        crate::net::Mode::parse(if m.is_empty() { &self.config.network.default_mode } else { m })
    }

    /// Alanın yerel proxy dinleyicisini açar (yoksa) ve alan ayarlarını ağ katmanına aktarır.
    pub fn ensure_net(&self, ws: &str) -> std::io::Result<u16> {
        let net = crate::net::get();
        let port = net.ensure_listener(ws, self.mode_of(ws))?;
        if let Some(w) = self.workspace(ws) {
            net.set_proxy(ws, Some(w.proxy_url.clone()), w.trust_proxy_cert);
        }
        Ok(port)
    }

    fn is_ephemeral(&self, ws: &str) -> bool {
        self.workspace(ws).map(|w| w.ephemeral).unwrap_or(false)
    }

    fn fp_seed(&mut self, ws: &str) -> u32 {
        *self.fp_seeds.entry(ws.to_string()).or_insert_with(rand::random)
    }

    fn compute_state(&self, t: &Tab) -> &'static str {
        if t.view.is_none() && !t.creating {
            return if is_internal(&t.info.url) { "internal" } else { "discarded" };
        }
        if self.visible_target() == Some(t.info.id) {
            "active"
        } else if t.suspended {
            "suspended"
        } else {
            "background"
        }
    }

    fn info(&self, t: &Tab) -> TabInfo {
        let mut i = t.info.clone();
        i.state = self.compute_state(t);
        i
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            workspaces: self.workspaces.clone(),
            active_workspace: self.active_ws.clone(),
            tabs: self.tabs.values().map(|t| self.info(t)).collect(),
            order: self.order.clone(),
            active: self.active.clone(),
        }
    }

    fn emit_tab(&self, id: u64) {
        if let Some(t) = self.tabs.get(&id) {
            let _ = self.app.emit("tab-updated", self.info(t));
        }
    }

    fn emit_order(&self, ws: &str) {
        let _ = self.app.emit(
            "tab-order",
            serde_json::json!({ "workspace": ws, "order": self.order.get(ws).cloned().unwrap_or_default() }),
        );
    }

    fn emit_active(&self, ws: &str) {
        let _ = self.app.emit(
            "active-changed",
            serde_json::json!({
                "workspace": ws,
                "tab": self.active.get(ws).copied().flatten(),
                "activeWorkspace": self.active_ws,
            }),
        );
    }

    fn emit_snapshot(&self) {
        let _ = self.app.emit("snapshot", self.snapshot());
    }

    /// Görünür olması gereken sekme: aktif alanın aktif sekmesi.
    fn visible_target(&self) -> Option<u64> {
        self.active.get(&self.active_ws).copied().flatten()
    }

    fn sort_pinned_first(&mut self, ws: &str) {
        if let Some(order) = self.order.get_mut(ws) {
            let tabs = &self.tabs;
            order.sort_by_key(|id| !tabs.get(id).map(|t| t.info.pinned).unwrap_or(false));
        }
    }

    fn update_window_title(&self) {
        let title = self
            .visible_target()
            .and_then(|id| self.tabs.get(&id))
            .filter(|t| !is_internal(&t.info.url) && !t.info.title.is_empty())
            .map(|t| format!("{} — Kuzgun", t.info.title))
            .unwrap_or_else(|| "Kuzgun".into());
        if let Some(w) = self.app.get_window("main") {
            let _ = w.set_title(&title);
        }
    }

    // ───────────── görünürlük ve yerleşim ─────────────

    fn host_rect(&self) -> RECT {
        if self.fullscreen {
            webview::client_rect(self.main_hwnd)
        } else {
            self.bounds
        }
    }

    fn view_rect(&self) -> RECT {
        let r = self.host_rect();
        RECT { left: 0, top: 0, right: r.right - r.left, bottom: r.bottom - r.top }
    }

    pub fn set_content_bounds(&mut self, r: RECT) {
        self.bounds = r;
        self.apply_host_layout();
    }

    fn apply_host_layout(&self) {
        let radius = if self.fullscreen { 0 } else { self.content_radius_px() };
        webview::place_host(self.host, self.host_rect(), radius);
        let vr = self.view_rect();
        if let Some(t) = self.visible_target().and_then(|id| self.tabs.get(&id)) {
            if let Some(v) = &t.view {
                v.set_bounds(vr);
            }
        }
    }

    fn content_radius_px(&self) -> i32 {
        let scale = self.app.get_window("main").and_then(|w| w.scale_factor().ok()).unwrap_or(1.0);
        (self.config.appearance.content_radius * scale).round() as i32
    }

    /// Hangi webview'in görünür olacağını yeniden hesaplar; gerekirse oluşturur.
    fn refresh_visibility(&mut self) {
        let target = self.visible_target();
        let vr = self.view_rect();
        let low_mem = self.config.performance.low_memory_background;
        let mut changed = vec![];

        for t in self.tabs.values_mut() {
            let Some(v) = &mut t.view else { continue };
            let want = Some(t.info.id) == target && !self.minimized;
            if v.visible != want {
                if want {
                    v.set_bounds(vr);
                    v.set_visible(true);
                    v.set_memory_low(false);
                    t.suspended = false;
                    t.hidden_since = None;
                } else {
                    v.set_visible(false);
                    if low_mem {
                        v.set_memory_low(true);
                    }
                    t.hidden_since = Some(Instant::now());
                }
                changed.push(t.info.id);
            }
        }

        let show_host = target
            .and_then(|id| self.tabs.get(&id))
            .map(|t| !is_internal(&t.info.url))
            .unwrap_or(false)
            && !self.frozen;
        if show_host != self.host_visible {
            self.host_visible = show_host;
            webview::show_host(self.host, show_host);
        }
        for id in changed {
            self.emit_tab(id);
        }
    }

    // ───────────── webview oluşturma ─────────────

    fn ensure_view(&mut self, id: u64) {
        let Some(tab) = self.tabs.get_mut(&id) else { return };
        if tab.view.is_some() || tab.creating || is_internal(&tab.info.url) {
            return;
        }
        tab.creating = true;
        tab.info.loading = true;
        let ws = tab.info.workspace.clone();
        match self.envs.get_mut(&ws) {
            Some(EnvSlot::Ready(env)) => {
                let env = env.clone();
                webview::create_controller(&env, self.host, id);
            }
            Some(EnvSlot::Pending(list)) => list.push(id),
            None => {
                // Tüm trafik alanın yerel proxy portundan geçer (mod değişimi yeniden başlatma gerektirmez).
                let port = match self.ensure_net(&ws) {
                    Ok(p) => p,
                    Err(e) => {
                        eprintln!("[kuzgun] yerel proxy açılamadı: {e}");
                        if let Some(t) = self.tabs.get_mut(&id) {
                            t.creating = false;
                            t.info.loading = false;
                        }
                        return;
                    }
                };
                self.envs.insert(ws.clone(), EnvSlot::Pending(vec![id]));
                let dir = self.paths.workspace_dir(&ws);
                let lang = if self.config.general.language == "en" { "en-US" } else { "tr-TR" };
                let args = crate::net::browser_args(port, self.config.privacy.block_webrtc_leak);
                webview::create_environment(&dir, lang, ws, &args);
            }
        }
        self.emit_tab(id);
    }

    pub fn on_env_ready(&mut self, ws: String, env: windows::core::Result<ICoreWebView2Environment>) {
        match env {
            Ok(env) => {
                let waiting = match self.envs.insert(ws.clone(), EnvSlot::Ready(env.clone())) {
                    Some(EnvSlot::Pending(list)) => list,
                    _ => vec![],
                };
                for id in waiting {
                    if self.tabs.get(&id).map(|t| t.creating).unwrap_or(false) {
                        webview::create_controller(&env, self.host, id);
                    }
                }
            }
            Err(e) => {
                eprintln!("[kuzgun] WebView2 ortamı oluşturulamadı ({ws}): {e}");
                if let Some(EnvSlot::Pending(list)) = self.envs.remove(&ws) {
                    for id in list {
                        if let Some(t) = self.tabs.get_mut(&id) {
                            t.creating = false;
                            t.info.loading = false;
                        }
                        self.emit_tab(id);
                    }
                }
            }
        }
    }

    pub fn on_controller_ready(
        &mut self,
        id: u64,
        controller: windows::core::Result<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller>,
    ) {
        let controller = match controller {
            Ok(c) => c,
            Err(e) => {
                eprintln!("[kuzgun] sekme {id} için webview oluşturulamadı: {e}");
                if let Some(t) = self.tabs.get_mut(&id) {
                    t.creating = false;
                    t.info.loading = false;
                }
                self.emit_tab(id);
                return;
            }
        };
        let Some(tab) = self.tabs.get_mut(&id) else {
            // Sekme bu sırada kapatıldı.
            unsafe {
                let _ = controller.Close();
            }
            return;
        };
        tab.creating = false;
        let popup = tab.popup.take();
        let ws = tab.info.workspace.clone();
        let Some(EnvSlot::Ready(env)) = self.envs.get(&ws) else {
            if let Some(p) = popup {
                p.complete(None);
            }
            return;
        };
        let env = env.clone();
        let seed = self.fp_seed(&ws);
        let tab = self.tabs.get_mut(&id).expect("sekme var");
        match webview::setup(&self.app, id, controller, &env, &ws, &self.config, seed) {
            Ok(view) => {
                match popup {
                    // Açılır pencere: WebView2 kendisi gezinir, açan sayfayla bağlantı (window.opener) korunur.
                    Some(p) => p.complete(Some(&view.core)),
                    None => view.navigate(&tab.info.url.clone()),
                }
                tab.view = Some(view);
                if let Some(sub) = self.cdp_subs.get(&id).cloned() {
                    self.apply_cdp_sub(id, &sub);
                }
                self.refresh_visibility();
                if self.visible_target() == Some(id) {
                    if let Some(v) = &self.tabs[&id].view {
                        v.focus();
                    }
                }
            }
            Err(e) => {
                eprintln!("[kuzgun] webview ayarlanamadı: {e}");
                if let Some(p) = popup {
                    p.complete(None);
                }
            }
        }
        self.emit_tab(id);
    }

    // ───────────── webview olayları ─────────────

    pub fn on_title(&mut self, id: u64, title: String) {
        let eph = self.tabs.get(&id).map(|t| self.is_ephemeral(&t.info.workspace)).unwrap_or(false);
        if let Some(t) = self.tabs.get_mut(&id) {
            if !eph {
                self.app.state::<Store>().update_title(&t.info.url, &title);
            }
            t.info.title = title;
            self.dirty = true;
        }
        self.emit_tab(id);
        if self.visible_target() == Some(id) {
            self.update_window_title();
        }
    }

    pub fn on_source(&mut self, id: u64, url: String) {
        if let Some(t) = self.tabs.get_mut(&id) {
            if !url.is_empty() && url != "about:blank" {
                t.info.url = url;
                self.dirty = true;
            }
        }
        self.emit_tab(id);
    }

    pub fn on_loading(&mut self, id: u64, loading: bool) {
        if let Some(t) = self.tabs.get_mut(&id) {
            if loading && !t.info.loading {
                t.info.blocked = 0;
            }
            t.info.loading = loading;
            if let Some(v) = &t.view {
                t.info.can_back = v.can_back();
                t.info.can_forward = v.can_forward();
            }
        }
        self.emit_tab(id);
    }

    pub fn on_nav_completed(&mut self, id: u64, success: bool) {
        if success {
            if let Some(t) = self.tabs.get(&id) {
                if !self.is_ephemeral(&t.info.workspace) {
                    self.app.state::<Store>().record_visit(&t.info.url, &t.info.title);
                }
            }
        }
        self.on_loading(id, false);
    }

    /// Engelleyici bir isteği durdurdu. Sayaç kabuğa en fazla saniyede dört kez gönderilir.
    pub fn on_blocked(&mut self, id: u64) {
        let Some(t) = self.tabs.get_mut(&id) else { return };
        t.info.blocked += 1;
        let now = Instant::now();
        let due = self.last_blocked_emit.get(&id).map(|l| now.duration_since(*l) >= Duration::from_millis(250)).unwrap_or(true);
        if due {
            self.last_blocked_emit.insert(id, now);
            self.emit_tab(id);
        }
    }

    pub fn on_history(&mut self, id: u64) {
        if let Some(t) = self.tabs.get_mut(&id) {
            if let Some(v) = &t.view {
                t.info.can_back = v.can_back();
                t.info.can_forward = v.can_forward();
            }
        }
        self.emit_tab(id);
    }

    pub fn on_favicon(&mut self, id: u64, favicon: Option<String>) {
        if let Some(t) = self.tabs.get_mut(&id) {
            t.info.favicon = favicon;
            self.dirty = true;
        }
        self.emit_tab(id);
    }

    pub fn on_audio(&mut self, id: u64, audible: bool, muted: bool) {
        if let Some(t) = self.tabs.get_mut(&id) {
            t.info.audible = audible;
            t.info.muted = muted;
        }
        self.emit_tab(id);
    }

    pub fn on_new_window(&mut self, opener: u64, url: String, background: bool, popup: Popup) {
        let Some(ws) = self.tabs.get(&opener).map(|t| t.info.workspace.clone()) else {
            popup.complete(None);
            return;
        };
        let env = match self.envs.get(&ws) {
            Some(EnvSlot::Ready(env)) => env.clone(),
            _ => {
                // Ortam yoksa (olmamalı) bağlantısız normal sekme olarak aç.
                popup.complete(None);
                self.create_tab(Some(url), Some(ws), !background, true);
                return;
            }
        };
        let info = self.create_tab_inner(Some(url), Some(ws), true);
        if let Some(t) = self.tabs.get_mut(&info.id) {
            t.popup = Some(popup);
            t.creating = true;
            t.info.loading = true;
        }
        webview::create_controller(&env, self.host, info.id);
        if !background {
            self.activate(info.id);
        }
    }

    pub fn on_fullscreen(&mut self, id: u64, fs: bool) {
        if self.visible_target() != Some(id) {
            return;
        }
        self.fullscreen = fs;
        if let Some(w) = self.app.get_window("main") {
            let _ = w.set_fullscreen(fs);
        }
        self.apply_host_layout();
    }

    pub fn on_suspended(&mut self, id: u64, ok: bool) {
        if let Some(t) = self.tabs.get_mut(&id) {
            if ok && t.view.as_ref().map(|v| !v.visible).unwrap_or(false) {
                t.suspended = true;
            }
        }
        self.emit_tab(id);
    }

    pub fn on_close_requested(&mut self, id: u64) {
        self.close_tab(id);
    }

    // ───────────── pencere olayları ─────────────

    pub fn on_window_moved(&self) {
        for t in self.tabs.values() {
            if let Some(v) = &t.view {
                if v.visible {
                    v.notify_parent_moved();
                }
            }
        }
    }

    /// Pencere odak aldığında odak ana pencerede kalırsa kısayollar çalışmaz:
    /// odağı aktif sayfaya (iç sayfaysa kabuğa) aktar. Kullanıcı bir yere tıkladıysa ona dokunma.
    pub fn on_window_focused(&self) {
        if !webview::has_own_focus(self.main_hwnd) {
            return;
        }
        match self.visible_target().and_then(|id| self.tabs.get(&id)).and_then(|t| t.view.as_ref()) {
            Some(v) if self.host_visible => v.focus(),
            _ => {
                if let Some(s) = self.app.get_webview("shell") {
                    let _ = s.set_focus();
                }
            }
        }
    }

    pub fn on_window_resized(&mut self, minimized: bool) {
        if minimized != self.minimized {
            self.minimized = minimized;
            self.refresh_visibility();
        }
        if self.fullscreen {
            self.apply_host_layout();
        }
        self.on_window_moved();
    }

    // ───────────── sekme işlemleri ─────────────

    pub fn create_tab(&mut self, url: Option<String>, ws: Option<String>, activate: bool, after_active: bool) -> TabInfo {
        let info = self.create_tab_inner(url, ws, after_active);
        if activate {
            self.activate(info.id);
        } else {
            self.ensure_view(info.id);
        }
        self.info(&self.tabs[&info.id])
    }

    /// Sekmeyi modele ekler, webview oluşturmaz.
    fn create_tab_inner(&mut self, url: Option<String>, ws: Option<String>, after_active: bool) -> TabInfo {
        let ws = ws.filter(|w| self.workspaces.iter().any(|x| &x.id == w)).unwrap_or_else(|| self.active_ws.clone());
        let id = self.next_id;
        self.next_id += 1;
        let url = url.filter(|u| !u.trim().is_empty()).unwrap_or_else(|| NEWTAB.to_string());

        let tab = Tab {
            info: TabInfo {
                id,
                workspace: ws.clone(),
                url,
                title: String::new(),
                favicon: None,
                loading: false,
                can_back: false,
                can_forward: false,
                state: "internal",
                pinned: false,
                audible: false,
                muted: false,
                blocked: 0,
            },
            view: None,
            creating: false,
            suspended: false,
            hidden_since: Some(Instant::now()),
            popup: None,
        };
        self.tabs.insert(id, tab);

        let active = self.active.get(&ws).copied().flatten();
        let order = self.order.entry(ws.clone()).or_default();
        let idx = match (after_active, active.and_then(|a| order.iter().position(|x| *x == a))) {
            (true, Some(p)) => p + 1,
            _ => order.len(),
        };
        order.insert(idx, id);
        self.sort_pinned_first(&ws);
        self.dirty = true;

        self.emit_tab(id);
        self.emit_order(&ws);
        self.info(&self.tabs[&id])
    }

    pub fn activate(&mut self, id: u64) {
        let Some(tab) = self.tabs.get(&id) else { return };
        let ws = tab.info.workspace.clone();
        let ws_changed = ws != self.active_ws;
        let prev = self.visible_target();

        self.active_ws = ws.clone();
        self.active.insert(ws.clone(), Some(id));
        self.ensure_view(id);
        self.refresh_visibility();

        if let Some(v) = self.tabs.get(&id).and_then(|t| t.view.as_ref()) {
            v.focus();
        }
        if let Some(p) = prev.filter(|p| *p != id) {
            self.emit_tab(p);
        }
        self.emit_tab(id);
        if ws_changed {
            self.emit_snapshot();
        } else {
            self.emit_active(&ws);
        }
        self.update_window_title();
        self.dirty = true;
    }

    pub fn close_tab(&mut self, id: u64) {
        let Some(tab) = self.tabs.remove(&id) else { return };
        self.cdp_subs.remove(&id);
        let ws = tab.info.workspace.clone();
        let order = self.order.entry(ws.clone()).or_default();
        let pos = order.iter().position(|x| *x == id).unwrap_or(0);
        order.retain(|x| *x != id);

        if let Some(p) = tab.popup {
            p.complete(None);
        }
        if !is_internal(&tab.info.url) {
            self.closed.push(ClosedTab { workspace: ws.clone(), url: tab.info.url.clone(), index: pos, pinned: tab.info.pinned });
            if self.closed.len() > CLOSED_LIMIT {
                self.closed.remove(0);
            }
        }
        if let Some(v) = tab.view {
            v.close();
        }
        let _ = self.app.emit("tab-closed", serde_json::json!({ "id": id }));

        let was_active = self.active.get(&ws).copied().flatten() == Some(id);
        let order = &self.order[&ws];
        let next = if order.is_empty() { None } else { Some(order[pos.min(order.len() - 1)]) };
        self.emit_order(&ws);
        self.dirty = true;

        if was_active {
            self.active.insert(ws.clone(), next);
            match next {
                Some(n) if ws == self.active_ws => self.activate(n),
                Some(_) => self.emit_active(&ws),
                None => {
                    // Alanda sekme kalmadıysa boş bir yeni sekme aç (web süreci başlatmaz).
                    self.create_tab(None, Some(ws.clone()), ws == self.active_ws, false);
                }
            }
        }
        self.refresh_visibility();
    }

    pub fn reopen_closed(&mut self) {
        let Some(c) = self.closed.pop() else { return };
        let ws = if self.workspaces.iter().any(|w| w.id == c.workspace) { c.workspace } else { self.active_ws.clone() };
        let info = self.create_tab(Some(c.url), Some(ws.clone()), true, false);
        if c.pinned {
            self.set_pinned(info.id, true);
        }
        self.move_tab(info.id, c.index);
    }

    pub fn navigate(&mut self, id: u64, url: String) {
        let Some(tab) = self.tabs.get_mut(&id) else { return };
        if is_internal(&url) {
            tab.info.url = url;
            tab.info.title.clear();
            tab.info.favicon = None;
            if let Some(v) = tab.view.take() {
                v.close();
            }
            self.refresh_visibility();
            self.emit_tab(id);
            return;
        }
        tab.info.url = url.clone();
        if let Some(v) = &tab.view {
            v.navigate(&url);
            v.focus();
        } else {
            self.ensure_view(id);
        }
        self.refresh_visibility();
        self.dirty = true;
        self.emit_tab(id);
    }

    pub fn with_view(&mut self, id: u64, f: impl FnOnce(&View)) {
        if let Some(v) = self.tabs.get(&id).and_then(|t| t.view.as_ref()) {
            f(v);
        } else if self.tabs.get(&id).map(|t| !is_internal(&t.info.url)).unwrap_or(false) {
            // Atılmış sekme: önce yeniden oluştur.
            self.ensure_view(id);
        }
    }

    pub fn reload(&mut self, id: u64, hard: bool) {
        self.with_view(id, |v| if hard { v.hard_reload() } else { v.reload() });
    }

    pub fn set_pinned(&mut self, id: u64, pinned: bool) {
        let Some(t) = self.tabs.get_mut(&id) else { return };
        t.info.pinned = pinned;
        let ws = t.info.workspace.clone();
        self.sort_pinned_first(&ws);
        self.dirty = true;
        self.emit_tab(id);
        self.emit_order(&ws);
    }

    pub fn set_muted(&mut self, id: u64, muted: bool) {
        if let Some(t) = self.tabs.get_mut(&id) {
            if let Some(v) = &t.view {
                v.set_muted(muted);
            }
            t.info.muted = muted;
        }
        self.emit_tab(id);
    }

    pub fn move_tab(&mut self, id: u64, index: usize) {
        let Some(ws) = self.tabs.get(&id).map(|t| t.info.workspace.clone()) else { return };
        let order = self.order.entry(ws.clone()).or_default();
        order.retain(|x| *x != id);
        let idx = index.min(order.len());
        order.insert(idx, id);
        self.sort_pinned_first(&ws);
        self.dirty = true;
        self.emit_order(&ws);
    }

    pub fn duplicate(&mut self, id: u64) -> Option<TabInfo> {
        let t = self.tabs.get(&id)?;
        let (url, ws) = (t.info.url.clone(), t.info.workspace.clone());
        Some(self.create_tab(Some(url), Some(ws), true, true))
    }

    pub fn suspend_now(&mut self, id: u64) {
        if self.visible_target() == Some(id) {
            return;
        }
        if let Some(v) = self.tabs.get(&id).and_then(|t| t.view.as_ref()) {
            v.try_suspend(id);
        }
    }

    pub fn focus_content(&self) {
        if let Some(v) = self.visible_target().and_then(|id| self.tabs.get(&id)).and_then(|t| t.view.as_ref()) {
            v.focus();
        }
    }

    /// Aktif sekme bir web sayfası mı (yeni sekme sayfası değil)?
    pub fn snapshot_active_is_web(&self) -> bool {
        self.visible_target()
            .and_then(|id| self.tabs.get(&id))
            .map(|t| !is_internal(&t.info.url))
            .unwrap_or(false)
    }

    // ───────────── anlık görüntü / dondurma ─────────────

    /// Aktif sayfanın JPEG anlık görüntüsünü alır (kabuk açılır öğe çizerken arkada göstermek için).
    pub fn capture_active(&mut self, done: Box<dyn FnOnce(Option<String>) + Send>) {
        match self.visible_target().and_then(|id| self.tabs.get(&id)).and_then(|t| t.view.as_ref()) {
            Some(v) if self.host_visible => v.capture(done),
            _ => done(None),
        }
    }

    pub fn set_frozen(&mut self, frozen: bool) {
        self.frozen = frozen;
        self.refresh_visibility();
    }

    pub fn memory_stats(&self) -> serde_json::Value {
        let (mut live, mut suspended, mut discarded) = (0, 0, 0);
        for t in self.tabs.values() {
            match self.compute_state(t) {
                "active" | "background" => live += 1,
                "suspended" => suspended += 1,
                "discarded" => discarded += 1,
                _ => {}
            }
        }
        serde_json::json!({ "live": live, "suspended": suspended, "discarded": discarded })
    }

    // ───────────── çalışma alanları ─────────────

    pub fn create_workspace(&mut self, name: String, color: String, icon: String) -> Workspace {
        let id = format!(
            "ws-{:x}",
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
        );
        let ws = Workspace {
            id: id.clone(),
            name,
            color,
            icon,
            network: String::new(),
            ephemeral: false,
            proxy_url: String::new(),
            trust_proxy_cert: false,
        };
        self.workspaces.push(ws.clone());
        self.order.insert(id.clone(), vec![]);
        self.active.insert(id, None);
        self.dirty = true;
        let _ = self.app.emit("workspaces-changed", &self.workspaces);
        ws
    }

    pub fn update_workspace(&mut self, ws: Workspace) {
        if let Some(w) = self.workspaces.iter_mut().find(|w| w.id == ws.id) {
            *w = ws;
        }
        self.dirty = true;
        let _ = self.app.emit("workspaces-changed", &self.workspaces);
    }

    pub fn delete_workspace(&mut self, id: &str) {
        if self.workspaces.len() <= 1 {
            return;
        }
        let ids: Vec<u64> = self.order.remove(id).unwrap_or_default();
        for tid in ids {
            if let Some(t) = self.tabs.remove(&tid) {
                if let Some(v) = t.view {
                    v.close();
                }
            }
        }
        self.active.remove(id);
        // Ortamı bırakınca o alanın tarayıcı süreçleri kapanır. Veri klasörü diskte kalır.
        self.envs.remove(id);
        crate::net::get().forget(id);
        self.workspaces.retain(|w| w.id != id);
        self.dirty = true;
        if self.active_ws == id {
            let first = self.workspaces[0].id.clone();
            self.activate_workspace(&first);
        } else {
            self.emit_snapshot();
        }
    }

    /// Alanın ağ modunu değiştirir; açık bağlantılar kesilir, yeni bağlantılar yeni yoldan gider.
    pub fn set_network(&mut self, id: &str, mode: &str) {
        let Some(w) = self.workspaces.iter_mut().find(|w| w.id == id) else { return };
        w.network = mode.to_string();
        let m = self.mode_of(id);
        crate::net::get().set_mode(id, m);
        self.dirty = true;
        let _ = self.app.emit("workspaces-changed", &self.workspaces);
    }

    pub fn set_ws_proxy(&mut self, id: &str, url: String, trust: bool) {
        if let Some(w) = self.workspaces.iter_mut().find(|w| w.id == id) {
            w.proxy_url = url.trim().to_string();
            w.trust_proxy_cert = trust;
        }
        crate::net::get().set_proxy(id, Some(url), trust);
        self.dirty = true;
        let _ = self.app.emit("workspaces-changed", &self.workspaces);
    }

    // ───────────── araç paneli (CDP) ─────────────

    fn apply_cdp_sub(&self, id: u64, sub: &CdpSub) {
        let Some(v) = self.tabs.get(&id).and_then(|t| t.view.as_ref()) else { return };
        v.cdp_subscribe(&self.app, id, &sub.events);
        for m in &sub.enables {
            v.cdp_call(m, "{}", Box::new(|_| {}));
        }
    }

    pub fn cdp_subscribe(&mut self, id: u64, events: Vec<String>, enables: Vec<String>) {
        let sub = CdpSub { events, enables };
        self.apply_cdp_sub(id, &sub);
        self.cdp_subs.insert(id, sub);
    }

    pub fn cdp_unsubscribe(&mut self, id: u64) {
        if self.cdp_subs.remove(&id).is_some() {
            if let Some(v) = self.tabs.get(&id).and_then(|t| t.view.as_ref()) {
                v.cdp_unsubscribe();
                v.cdp_call("Network.disable", "{}", Box::new(|_| {}));
                v.cdp_call("Security.disable", "{}", Box::new(|_| {}));
            }
        }
    }

    pub fn cdp_call(&mut self, id: u64, method: &str, params: &str, done: Box<dyn FnOnce(Result<String, String>) + Send>) {
        match self.tabs.get(&id).and_then(|t| t.view.as_ref()) {
            Some(v) => v.cdp_call(method, params, done),
            None => done(Err("sekme yüklü değil".into())),
        }
    }

    /// Başlık kuralları değişince istek yakalama filtrelerini güncelle.
    pub fn refresh_filters(&self) {
        for t in self.tabs.values() {
            if let Some(v) = &t.view {
                v.apply_settings(&self.config);
            }
        }
    }

    /// Kabuktaki araç panelini açtırır (ör. sağ tık → kodçözücü).
    pub fn open_tool(&self, panel: &str, input: String) {
        let _ = self.app.emit("tools-open", serde_json::json!({ "panel": panel, "input": input }));
    }

    pub fn active_workspace(&self) -> String {
        self.active_ws.clone()
    }

    pub fn set_ephemeral(&mut self, id: &str, eph: bool) {
        if let Some(w) = self.workspaces.iter_mut().find(|w| w.id == id) {
            w.ephemeral = eph;
        }
        self.dirty = true;
        let _ = self.app.emit("workspaces-changed", &self.workspaces);
    }

    pub fn activate_workspace(&mut self, id: &str) {
        if !self.workspaces.iter().any(|w| w.id == id) {
            return;
        }
        let target = self.active.get(id).copied().flatten().or_else(|| self.order.get(id).and_then(|o| o.first().copied()));
        match target {
            Some(t) => self.activate(t),
            None => {
                self.active_ws = id.to_string();
                self.create_tab(None, Some(id.to_string()), true, false);
            }
        }
        self.emit_snapshot();
    }

    // ───────────── uyutma zamanlayıcısı ─────────────

    /// Periyodik: arka plandaki sekmeleri uyutur veya bellekten atar; oturumu kaydeder.
    pub fn tick(&mut self) {
        let perf = self.config.performance.clone();
        let target = self.visible_target();
        let now = Instant::now();
        let mut discard = vec![];
        let mut suspend = vec![];

        for t in self.tabs.values() {
            if Some(t.info.id) == target || t.view.is_none() || t.creating {
                continue;
            }
            if perf.keep_audible_awake && t.info.audible && !t.info.muted {
                continue;
            }
            let Some(since) = t.hidden_since else { continue };
            let idle = now.duration_since(since);
            if perf.discard_after_secs > 0 && idle >= Duration::from_secs(perf.discard_after_secs) {
                discard.push(t.info.id);
            } else if perf.suspend_after_secs > 0 && !t.suspended && idle >= Duration::from_secs(perf.suspend_after_secs) {
                suspend.push(t.info.id);
            }
        }

        for id in suspend {
            if let Some(v) = self.tabs.get(&id).and_then(|t| t.view.as_ref()) {
                v.try_suspend(id);
            }
        }
        for id in discard {
            if let Some(t) = self.tabs.get_mut(&id) {
                if let Some(v) = t.view.take() {
                    v.close();
                }
                t.suspended = false;
                t.info.loading = false;
            }
            self.emit_tab(id);
        }

        if self.dirty {
            self.save_session();
        }
    }

    // ───────────── config ─────────────

    pub fn apply_config(&mut self, cfg: Config) {
        let lang_changed = cfg.general.language != self.config.general.language;
        crate::keys::set_bindings(cfg.keybindings.iter());
        crate::net::get().set_config(cfg.net_config());
        crate::adblock::set_settings(cfg.privacy.adblock, cfg.privacy.adblock_allowlist.clone());
        if cfg.privacy.adblock && !crate::adblock::is_loaded() {
            crate::adblock::start(&self.app, self.paths.adblock_dir(), cfg.privacy.adblock_lists.clone());
        }
        // Varsayılan mod değiştiyse, kendi modu olmayan alanlar yeni varsayılana geçer.
        if cfg.network.default_mode != self.config.network.default_mode {
            for w in self.workspaces.iter().filter(|w| w.network.is_empty()) {
                crate::net::get().set_mode(&w.id, crate::net::Mode::parse(&cfg.network.default_mode));
            }
        }
        for t in self.tabs.values() {
            if let Some(v) = &t.view {
                v.apply_settings(&cfg);
            }
        }
        self.config = cfg;
        self.apply_host_layout();
        if lang_changed {
            // Dil, ortam oluşturulurken verilir; yeni sekmeler yeni ortam diliyle açılır.
        }
        let _ = self.app.emit("config-changed", &self.config);
    }

    // ───────────── oturum ─────────────

    fn read_session(&self) -> Option<Session> {
        let plain = self.paths.session_file();
        let enc = plain.with_extension("json.enc");
        let bytes = match std::fs::read(&enc) {
            Ok(b) => crate::crypto::unprotect(&b).ok()?,
            Err(_) => std::fs::read(&plain).ok()?,
        };
        serde_json::from_slice(&bytes).ok()
    }

    fn default_workspace(&self) -> Workspace {
        let en = self.config.general.language == "en";
        Workspace {
            id: "default".into(),
            name: if en { "Personal".into() } else { "Kişisel".into() },
            color: "#7c8cff".into(),
            icon: "●".into(),
            network: String::new(),
            ephemeral: false,
            proxy_url: String::new(),
            trust_proxy_cert: false,
        }
    }

    fn restore(&mut self) {
        let session: Session = self.read_session().unwrap_or_default();

        self.workspaces = if session.workspaces.is_empty() { vec![self.default_workspace()] } else { session.workspaces };
        self.next_id = session.next_id.max(1);
        let keep_all = self.config.general.restore_session;

        // Geçici alanlar: önceki oturumun izleri (çerez, önbellek, sekmeler) silinir.
        for w in self.workspaces.iter().filter(|w| w.ephemeral) {
            let _ = std::fs::remove_dir_all(self.paths.workspace_dir(&w.id));
        }
        for st in session.tabs {
            if !keep_all && !st.pinned {
                continue;
            }
            if self.workspaces.iter().any(|w| w.id == st.workspace && w.ephemeral) {
                continue;
            }
            if !self.workspaces.iter().any(|w| w.id == st.workspace) {
                continue;
            }
            self.next_id = self.next_id.max(st.id + 1);
            self.tabs.insert(
                st.id,
                Tab {
                    info: TabInfo {
                        id: st.id,
                        workspace: st.workspace,
                        url: st.url,
                        title: st.title,
                        favicon: st.favicon,
                        loading: false,
                        can_back: false,
                        can_forward: false,
                        state: "discarded",
                        pinned: st.pinned,
                        audible: false,
                        muted: false,
                        blocked: 0,
                    },
                    view: None,
                    creating: false,
                    suspended: false,
                    hidden_since: Some(Instant::now()),
                    popup: None,
                },
            );
        }
        for ws in &self.workspaces {
            let order: Vec<u64> = session
                .order
                .get(&ws.id)
                .map(|o| o.iter().copied().filter(|id| self.tabs.contains_key(id)).collect())
                .unwrap_or_default();
            let active = session.active.get(&ws.id).copied().flatten().filter(|id| order.contains(id));
            self.active.insert(ws.id.clone(), active.or_else(|| order.first().copied()));
            self.order.insert(ws.id.clone(), order);
        }
        self.active_ws = if self.workspaces.iter().any(|w| w.id == session.active_workspace) {
            session.active_workspace
        } else {
            self.workspaces[0].id.clone()
        };
    }

    /// Kabuk hazır olunca çağrılır: aktif sekmeyi yükler (diğerleri tıklanınca yüklenir).
    pub fn start(&mut self) {
        let ws = self.active_ws.clone();
        match self.active.get(&ws).copied().flatten() {
            Some(id) => self.activate(id),
            None => {
                let home = self.config.general.homepage.clone();
                self.create_tab(Some(home), Some(ws), true, false);
            }
        }
    }

    pub fn save_session(&mut self) {
        let s = Session {
            active_workspace: self.active_ws.clone(),
            workspaces: self.workspaces.clone(),
            tabs: self
                .tabs
                .values()
                .map(|t| SavedTab {
                    id: t.info.id,
                    workspace: t.info.workspace.clone(),
                    url: t.info.url.clone(),
                    title: t.info.title.clone(),
                    favicon: t.info.favicon.clone(),
                    pinned: t.info.pinned,
                })
                .collect(),
            order: self.order.clone(),
            active: self.active.clone(),
            next_id: self.next_id,
        };
        let _ = std::fs::create_dir_all(&self.paths.data_dir);
        if let Ok(json) = serde_json::to_vec(&s) {
            let plain = self.paths.session_file();
            let enc = plain.with_extension("json.enc");
            if self.config.privacy.encrypt_data {
                if let Ok(sealed) = crate::crypto::protect(&json) {
                    if crate::crypto::write_atomic(&enc, &sealed).is_ok() && plain.exists() {
                        crate::crypto::shred(&plain);
                    }
                }
            } else if crate::crypto::write_atomic(&plain, &json).is_ok() {
                let _ = std::fs::remove_file(&enc);
            }
        }
        self.dirty = false;
    }

    pub fn shutdown(&mut self) {
        self.save_session();
        for t in self.tabs.values_mut() {
            if let Some(v) = t.view.take() {
                v.close();
            }
        }
        self.envs.clear();
    }
}
