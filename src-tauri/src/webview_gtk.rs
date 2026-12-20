//! WebKitGTK ile konuşan katman (Linux). Windows'taki webview.rs ile aynı adları sunar; browser.rs ikisini de
//! aynı biçimde kullanır.
//!
//! Sekmeler Tauri webview'i DEĞİL, ham WebKitWebView'lerdir:
//!  * Web sayfalarına hiçbir Tauri/IPC betiği enjekte edilmez.
//!  * Çalışma alanı başına ayrı WebKitWebContext (veri klasörü, proxy, Tor'da saat dilimi ve dil).
//!
//! Yerleşim: Tauri kabuk webview'ini pencerenin dikey kutusuna koyar. Açılışta kabuk bir GtkOverlay'in ana
//! çocuğu yapılır; içerik alanı ("host") o katmanın üstünde duran bir GtkFixed'tir, sekmeler onun içindedir.
//!
//! Windows sürümünden farklar (WebKitGTK'nin sunmadığı ya da başka biçimde sunduğu şeyler):
//!  * Chromium eklentileri ve DevTools protokolü (CDP) yok: araç panelinin ağ izleme kısmı çalışmaz.
//!  * Reklam engelleme WebKit içerik engelleyici kurallarıyla yapılır; engellenen istek sayılamaz.
//!  * İstek başlığı kuralları uygulanamaz (WebKit, istekleri arayüz sürecine göstermez).
//!  * Sekme uyutma yok; arka plandaki sekmeler süre dolunca bellekten atılır.

use crate::adblock;
use crate::browser;
use crate::config::Config;
use crate::keys;
use crate::rect::RECT;
use base64::Engine as _;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use tauri::{AppHandle, Emitter};
use webkit2gtk::*;
// gtk::prelude ile aynı adlı trait'ler: açıkça seç.
use javascriptcore::ValueExt as _;
use webkit2gtk::SettingsExt as _;

const FINGERPRINT_JS: &str = include_str!("fingerprint.js");

/// Tor alanlarında gösterilen kimlik. Motor WebKit olduğu için en tutarlı kalabalık Mac'teki Safari'dir: Chrome ya da
/// Firefox gibi görünmeye çalışmak, motor farkından (CSS/JS özellikleri) kolayca yakalanırdı. macOS sürümü Safari'de
/// 10_15_7'de dondurulmuştur; Safari sürümü yeni bir Safari çıktıkça güncellenmeli.
pub const TOR_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.0 Safari/605.1.15";

/// Başlık kurallarını uygulayan web süreci eklentisi (linux/webext.c, build.rs derler).
const WEBEXT_SO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/libkuzgun-webext.so"));

/// Eklentiye giden kurallar: a(sbss) = (sunucu, sil mi, ad, değer). Yalnızca etkin ve adı dolu olanlar.
fn rules_variant() -> glib::Variant {
    let rules: Vec<(String, bool, String, String)> = crate::tools::rules()
        .into_iter()
        .filter(|r| r.enabled && !r.name.trim().is_empty())
        .map(|r| (r.host, r.action == "remove", r.name.trim().to_string(), r.value))
        .collect();
    rules.to_variant()
}

/// Eklentiyi veri klasörüne yazar (içerik değiştiyse) ve klasörünü döndürür.
fn ensure_webext(data_dir: &Path) -> Option<std::path::PathBuf> {
    let dir = data_dir.join("webext");
    std::fs::create_dir_all(&dir).ok()?;
    let file = dir.join("libkuzgun-webext.so");
    if std::fs::read(&file).ok().as_deref() != Some(WEBEXT_SO) {
        std::fs::write(&file, WEBEXT_SO).ok()?;
    }
    Some(dir)
}

/// Parmak izi gürültüsünde gösterilen ekran kartı (WEBGL_debug_renderer_info). Tor'da kimlikle aynı: Mac'teki Safari.
const GL_TOR: &str = r#"{"37445":"Apple Inc.","37446":"Apple GPU"}"#;
/// Normal modda yaygın bir Linux dizüstü ekran kartı (gerçek model gizlenir).
const GL_LINUX: &str = r#"{"37445":"Intel","37446":"Mesa Intel(R) UHD Graphics 620 (KBL GT2)"}"#;

/// Kimlikle çelişen JavaScript değerlerini düzeltir (platform, WebGL, blob/data Worker'lar). Bkz. tor_identity.js.
const TOR_IDENTITY_JS: &str = include_str!("tor_identity.js");

// ─────────────────────────────── ortak arayüz ───────────────────────────────

/// Çalışma alanının tarayıcı ortamı.
#[derive(Clone)]
pub struct Env {
    ctx: WebContext,
    /// Bu ortamda WebRTC açık olabilir mi (yalnızca proxy'siz doğrudan modda).
    webrtc: bool,
    /// Tor alanı: tarayıcı kimliği ve platform gizlenir.
    tor: bool,
}

pub type Controller = WebView;
pub type Error = String;
pub type MainWin = gtk::ApplicationWindow;

/// İçerik alanı: kabuğun üstündeki katmanda duran, sekme görünümlerini taşıyan kap.
pub struct HostInner {
    overlay: gtk::Overlay,
    fixed: gtk::Fixed,
    /// İçerik kutusu, mantıksal piksel (x, y, genişlik, yükseklik).
    area: Cell<(i32, i32, i32, i32)>,
}
pub type Host = Rc<HostInner>;

/// Tor kimlik koruması ortam kurulurken verilir: saat dilimi ve dil WebKitWebContext düzeyindedir.
pub const TOR_PRIVACY_IN_ENV: bool = true;

/// Düşük bellek modunda web süreci başına bellek baskısı sınırı (MB). Bkz. create_environment.
const WEB_PROCESS_MEMORY_LIMIT_MB: u32 = 1024;

/// Geçici alanın verisi baştan bellekte tutulur (WebsiteDataManager::new_ephemeral): alan geçici yapılınca
/// ortamı yeniden kurulur.
pub const EPHEMERAL_IN_ENV: bool = true;

pub fn env_error(msg: &str) -> Error {
    msg.to_string()
}

pub fn is_busy_error(_e: &Error) -> bool {
    false
}

/// Kullanılmayacak görünümü kabından çıkarır; son başvuru bırakılınca WebKit kapatır.
pub fn discard_controller(c: Controller) {
    detach(&c);
}

fn detach(w: &WebView) {
    if let Some(parent) = w.parent().and_then(|p| p.downcast::<gtk::Container>().ok()) {
        parent.remove(w);
    }
}

// ─────────────────────────────── içerik alanı ───────────────────────────────

/// Kabuğu bir katmana (overlay) taşır ve içerik alanını kurar. Pencere ve kabuk oluşturulduktan sonra çağrılır.
pub fn create_host(win: &tauri::Window) -> Result<Host, Error> {
    let vbox = win.default_vbox().map_err(|e| e.to_string())?;
    let shell = vbox.children().into_iter().next().ok_or("kabuk webview'i bulunamadı")?;
    vbox.remove(&shell);
    let overlay = gtk::Overlay::new();
    overlay.add(&shell);
    vbox.pack_start(&overlay, true, true, 0);

    let fixed = gtk::Fixed::new();
    fixed.set_has_window(false);
    overlay.add_overlay(&fixed);
    let host = Rc::new(HostInner { overlay: overlay.clone(), fixed: fixed.clone(), area: Cell::new((0, 0, 0, 0)) });
    let weak = Rc::downgrade(&host);
    overlay.connect_get_child_position(move |_, child| {
        let h = weak.upgrade()?;
        if child != h.fixed.upcast_ref::<gtk::Widget>() {
            return None;
        }
        let (x, y, w, hgt) = h.area.get();
        Some(gtk::gdk::Rectangle::new(x, y, w.max(1), hgt.max(1)))
    });
    overlay.show();
    shell.show();
    Ok(host)
}

fn scale_of(w: &impl IsA<gtk::Widget>) -> f64 {
    w.scale_factor().max(1) as f64
}

/// Fiziksel piksel → mantıksal piksel (GTK).
fn logical(r: RECT, scale: f64) -> (i32, i32, i32, i32) {
    let x = (r.left as f64 / scale).round() as i32;
    let y = (r.top as f64 / scale).round() as i32;
    let w = ((r.right - r.left).max(0) as f64 / scale).round() as i32;
    let h = ((r.bottom - r.top).max(0) as f64 / scale).round() as i32;
    (x, y, w, h)
}

pub fn place_host(host: &Host, r: RECT, _radius: i32) {
    let area = logical(r, scale_of(&host.overlay));
    if host.area.get() != area {
        host.area.set(area);
        host.fixed.queue_resize();
        host.overlay.queue_resize();
    }
}

pub fn show_host(host: &Host, show: bool) {
    if show {
        host.fixed.show();
    } else {
        host.fixed.hide();
    }
}

/// Klavye odağı hiçbir alt öğede değil mi?
pub fn has_own_focus(win: &MainWin) -> bool {
    win.focused_widget().is_none()
}

pub fn client_rect(win: &MainWin) -> RECT {
    let a = win.allocation();
    let s = scale_of(win);
    RECT { left: 0, top: 0, right: (a.width() as f64 * s) as i32, bottom: (a.height() as f64 * s) as i32 }
}

// ─────────────────────────────── oluşturma ───────────────────────────────

fn languages(lang: &str, tor: bool) -> Vec<&'static str> {
    if tor {
        // Tor Browser ile aynı: ülke ve sistem dili sızmaz.
        vec!["en-US", "en"]
    } else if lang.starts_with("en") {
        vec!["en-US", "en"]
    } else {
        vec!["tr-TR", "tr", "en-US", "en"]
    }
}

pub fn create_environment(dir: &Path, lang: &str, ws: String, spec: &browser::EnvSpec) {
    let _ = std::fs::create_dir_all(dir);
    let manager = if spec.ephemeral {
        WebsiteDataManager::new_ephemeral()
    } else {
        WebsiteDataManager::builder()
            .base_data_directory(dir.join("data").to_string_lossy().to_string())
            .base_cache_directory(dir.join("cache").to_string_lossy().to_string())
            .build()
    };
    // Çerezler: WebKitGTK kendiliğinden yalnızca bellekte tutar; kalıcı alanda diske bağlanmazsa Kuzgun her
    // kapanışta tüm oturumları (girişleri) unutur. Geçici alanda bellekte kalır.
    if let Some(cm) = manager.cookie_manager() {
        cm.set_accept_policy(CookieAcceptPolicy::NoThirdParty);
        if !spec.ephemeral {
            cm.set_persistent_storage(&dir.join("cookies.sqlite").to_string_lossy(), CookiePersistentStorage::Sqlite);
        }
    }
    if spec.native {
        manager.set_network_proxy_settings(NetworkProxyMode::Default, None);
    } else {
        // Tüm trafik alanın yerel SOCKS5 dinleyicisine: ad çözümlemesi de orada (DoH / Tor / tünel) yapılır.
        let uri = format!("socks5://127.0.0.1:{}", spec.ports.first().copied().unwrap_or(0));
        let mut ps = NetworkProxySettings::new(Some(&uri), &["localhost", "127.0.0.1", "::1"]);
        manager.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut ps));
    }
    // Sertifika hataları: varsayılan "yükleme başarısız"; izin verilen proxy için tek tek onaylanır.
    manager.set_tls_errors_policy(TLSErrorsPolicy::Fail);
    let mut builder = WebContext::builder().website_data_manager(&manager);
    // Düşük bellek (performance.low_memory_background): WebKitGTK'de arka plan sekmesine bellek hedefi verilemez;
    // onun yerine web süreçlerine bellek baskısı sınırı konur. ~340 MB'ı aşan süreç önbelleklerini boşaltır, 512 MB'ta
    // daha sıkı temizler; süreç hiçbir zaman öldürülmez. Ölçüm (github.com): denemelerin çoğunda ~840 → ~600 MB; temizlik
    // zamanlamaya bağlı, her seferinde olmayabilir. Yoklama aralığı 10 sn'de etkisi belirgin azaldı.
    if spec.low_memory {
        let mut mp = MemoryPressureSettings::new();
        mp.set_memory_limit(WEB_PROCESS_MEMORY_LIMIT_MB);
        mp.set_conservative_threshold(0.33);
        mp.set_strict_threshold(0.5);
        mp.set_kill_threshold(0.0);
        mp.set_poll_interval(5.0);
        builder = builder.memory_pressure_settings(&mp);
    }
    if spec.tor {
        builder = builder.time_zone_override("UTC");
    }
    let ctx = builder.build();
    // DocumentBrowser da ölçüldü: bellekte fark yaratmadı, geri-ileri gezinmeyi yavaşlatırdı.
    ctx.set_cache_model(CacheModel::WebBrowser);
    // Başlık kuralları web sürecindeki eklentide uygulanır. Alan klasörü: <veri>/workspaces/<kimlik>.
    if let Some(ext) = dir.parent().and_then(Path::parent).and_then(ensure_webext) {
        ctx.set_web_extensions_directory(&ext.to_string_lossy());
        ctx.set_web_extensions_initialization_user_data(&rules_variant());
    }
    ctx.set_preferred_languages(&languages(lang, spec.tor));
    if spec.ephemeral {
        ctx.set_favicon_database_directory(None);
    } else {
        ctx.set_favicon_database_directory(Some(&dir.join("favicons").to_string_lossy()));
    }
    let env = Env { ctx, webrtc: spec.native && !spec.tor, tor: spec.tor };
    glib::idle_add_local_once(move || browser::post(move |b| b.on_env_ready(ws, Ok(env))));
}

fn new_settings(env: &Env) -> Settings {
    let s = Settings::new();
    s.set_enable_developer_extras(true);
    // Proxy'li modlarda yerel DNS'e hiçbir ad sorulmasın.
    s.set_enable_dns_prefetching(false);
    s.set_enable_webrtc(env.webrtc);
    s.set_enable_media_stream(env.webrtc);
    s.set_javascript_can_open_windows_automatically(false);
    s.set_enable_back_forward_navigation_gestures(true);
    s.set_enable_smooth_scrolling(true);
    s.set_enable_fullscreen(true);
    if env.tor {
        // HTTP başlığındaki User-Agent ve navigator.userAgent / appVersion birlikte değişir.
        s.set_user_agent(Some(TOR_USER_AGENT));
    }
    s
}

fn put_in_host(host: &Host, w: &WebView) {
    w.set_size_request(1, 1);
    host.fixed.put(w, 0, 0);
    w.hide();
}

pub fn create_controller(env: &Env, host: Host, id: u64) {
    let view = WebView::builder()
        .web_context(&env.ctx)
        .user_content_manager(&UserContentManager::new())
        .settings(&new_settings(env))
        .build();
    // Arka planını belirtmeyen sayfalar beyaz zemine çizilir (WebView2 ve diğer tarayıcılar gibi); koyu zeminde
    // siyah metinleri okunmuyordu. Koyu tema isteyen sayfalar `color-scheme` ile kendi zeminlerini koyulaştırır.
    view.set_background_color(&gtk::gdk::RGBA::WHITE);
    put_in_host(&host, &view);
    glib::idle_add_local_once(move || browser::post(move |b| b.on_controller_ready(id, Ok(view))));
}

/// window.open ile açılan görünüm "create" sinyalinde hazırlanmıştı: onu sekmeye bağla.
pub fn create_popup_controller(_env: &Env, host: Host, id: u64, popup: &Popup) {
    let view = popup.view.clone();
    put_in_host(&host, &view);
    glib::idle_add_local_once(move || browser::post(move |b| b.on_controller_ready(id, Ok(view))));
}

// ─────────────────────────────── kısayollar ───────────────────────────────

/// GDK tuş değeri → Windows sanal tuş kodu (keys.rs tabloları Windows kodlarıyla yazılmıştır).
fn vk_from_keyval(k: gtk::gdk::keys::Key) -> Option<u32> {
    use gtk::gdk::keys::constants as c;
    let raw = *k;
    let lower = k.to_lower();
    if let Some(ch) = lower.to_unicode() {
        if ch.is_ascii_lowercase() {
            return Some(ch.to_ascii_uppercase() as u32);
        }
        if ch.is_ascii_digit() {
            return Some(ch as u32);
        }
    }
    if (*c::F1..=*c::F24).contains(&raw) {
        return Some(0x70 + (raw - *c::F1));
    }
    if (*c::KP_0..=*c::KP_9).contains(&raw) {
        return Some(0x60 + (raw - *c::KP_0));
    }
    let k = lower;
    Some(match k {
        _ if k == c::Left => 0x25,
        _ if k == c::Up => 0x26,
        _ if k == c::Right => 0x27,
        _ if k == c::Down => 0x28,
        _ if k == c::Tab || k == c::ISO_Left_Tab => 0x09,
        _ if k == c::Return || k == c::KP_Enter => 0x0D,
        _ if k == c::Escape => 0x1B,
        _ if k == c::space => 0x20,
        _ if k == c::BackSpace => 0x08,
        _ if k == c::Delete => 0x2E,
        _ if k == c::Home => 0x24,
        _ if k == c::End => 0x23,
        _ if k == c::Page_Up => 0x21,
        _ if k == c::Page_Down => 0x22,
        _ if k == c::comma => 0xBC,
        _ if k == c::period => 0xBE,
        _ if k == c::minus || k == c::KP_Subtract => 0xBD,
        _ if k == c::equal || k == c::plus || k == c::KP_Add => 0xBB,
        _ if k == c::slash => 0xBF,
        _ if k == c::semicolon => 0xBA,
        _ if k == c::bracketleft => 0xDB,
        _ if k == c::bracketright => 0xDD,
        _ if k == c::backslash => 0xDC,
        _ if k == c::apostrophe => 0xDE,
        _ if k == c::grave => 0xC0,
        _ => return None,
    })
}

// ─────────────────────────────── reklam engelleyici ───────────────────────────────

/// Derlenmiş WebKit içerik engelleyicisi (tüm alanlarda ortak).
struct Filter(*mut ffi::WebKitUserContentFilter);
impl Drop for Filter {
    fn drop(&mut self) {
        unsafe { ffi::webkit_user_content_filter_unref(self.0) };
    }
}

thread_local! {
    static FILTER: RefCell<Option<Rc<Filter>>> = const { RefCell::new(None) };
    /// Kurulu filtrenin kuşak numarası (her yeni derlemede artar; 0 = filtre yok).
    static FILTER_GEN: Cell<usize> = const { Cell::new(0) };
}

const FILTER_ID: &std::ffi::CStr = c"kuzgun-adblock";
/// Kullanıcı içerik yöneticisine bağlı filtrenin kuşak numarası (GObject verisi olarak tutulur).
/// Adres değil numara tutulur: liste güncellenince eski filtre serbest bırakılır, adresi geçersizleşir.
const FILTER_KEY: &str = "kuzgun-filter-gen";

type FilterDone = Box<dyn FnOnce(Option<Rc<Filter>>)>;

unsafe extern "C" fn filter_ready(
    source: *mut glib::gobject_ffi::GObject,
    res: *mut gio::ffi::GAsyncResult,
    data: glib::ffi::gpointer,
) {
    let (load, done) = *unsafe { Box::from_raw(data as *mut (bool, FilterDone)) };
    let store = source as *mut ffi::WebKitUserContentFilterStore;
    let mut err: *mut glib::ffi::GError = std::ptr::null_mut();
    let f = unsafe {
        if load {
            ffi::webkit_user_content_filter_store_load_finish(store, res, &mut err)
        } else {
            ffi::webkit_user_content_filter_store_save_finish(store, res, &mut err)
        }
    };
    if !err.is_null() {
        let e: glib::Error = unsafe { glib::translate::from_glib_full(err) };
        if !load {
            eprintln!("[kuzgun] içerik engelleyici derlenemedi: {e}");
        }
    }
    done((!f.is_null()).then(|| Rc::new(Filter(f))));
}

fn filter_store(dir: &Path) -> *mut ffi::WebKitUserContentFilterStore {
    let _ = std::fs::create_dir_all(dir);
    let path = std::ffi::CString::new(dir.to_string_lossy().as_bytes()).unwrap_or_default();
    unsafe { ffi::webkit_user_content_filter_store_new(path.as_ptr()) }
}

/// glibc, serbest bırakılan büyük bellek bloklarını sisteme hemen geri vermez: liste derlemesinden (yüzlerce MB geçici
/// veri) sonra süreç gereksiz yere şişkin kalır. Boş belleği iade ettirir.
pub fn release_free_memory() {
    unsafe {
        libc::malloc_trim(0);
    }
}

fn set_filter(f: Option<Rc<Filter>>) {
    if f.is_none() {
        return;
    }
    FILTER.with(|c| *c.borrow_mut() = f);
    FILTER_GEN.with(|g| g.set(g.get() + 1));
    browser::post(|b| b.refresh_filters());
    release_free_memory();
}

/// Açılışta: daha önce derlenmiş engelleyiciyi yükler (ana iş parçacığında).
pub fn load_content_filter(dir: &Path) {
    let store = filter_store(dir);
    let data: Box<(bool, FilterDone)> = Box::new((true, Box::new(set_filter)));
    unsafe {
        ffi::webkit_user_content_filter_store_load(
            store,
            FILTER_ID.as_ptr(),
            std::ptr::null_mut(),
            Some(filter_ready),
            Box::into_raw(data) as glib::ffi::gpointer,
        );
        glib::gobject_ffi::g_object_unref(store as *mut _);
    }
}

/// Yeni kural listesini (WebKit içerik engelleyici JSON'u) derler ve tüm sekmelere uygular.
pub fn install_content_filter(dir: &Path, json: Vec<u8>) {
    let store = filter_store(dir);
    let bytes = glib::Bytes::from_owned(json);
    let data: Box<(bool, FilterDone)> = Box::new((false, Box::new(set_filter)));
    unsafe {
        ffi::webkit_user_content_filter_store_save(
            store,
            FILTER_ID.as_ptr(),
            glib::translate::ToGlibPtr::to_glib_none(&bytes).0,
            std::ptr::null_mut(),
            Some(filter_ready),
            Box::into_raw(data) as glib::ffi::gpointer,
        );
        glib::gobject_ffi::g_object_unref(store as *mut _);
    }
}

// ─────────────────────────────── kurulum ───────────────────────────────

fn ucm_ptr(ucm: &UserContentManager) -> *mut ffi::WebKitUserContentManager {
    glib::translate::ToGlibPtr::to_glib_none(ucm).0
}

fn png_data_url(surface: &cairo::Surface) -> Option<String> {
    let img = cairo::ImageSurface::try_from(surface.clone()).ok()?;
    let mut buf = Vec::new();
    img.write_to_png(&mut buf).ok()?;
    (!buf.is_empty())
        .then(|| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(buf)))
}

/// Yeni oluşturulan görünümü yapılandırır ve olaylarını bağlar.
pub fn setup(
    app: &AppHandle,
    id: u64,
    controller: Controller,
    env: &Env,
    ws: &str,
    cfg: &Config,
    fp_seed: u32,
) -> Result<View, Error> {
    let web = controller;

    web.connect_title_notify(move |v| {
        let title = v.title().map(|t| t.to_string()).unwrap_or_default();
        browser::post(move |b| b.on_title(id, title));
    });
    web.connect_uri_notify(move |v| {
        let url = v.uri().map(|t| t.to_string()).unwrap_or_default();
        browser::post(move |b| {
            b.on_source(id, url);
            b.on_history(id);
        });
    });

    let failed = Rc::new(Cell::new(false));
    let f2 = failed.clone();
    web.connect_load_changed(move |v, ev| match ev {
        LoadEvent::Started => {
            f2.set(false);
            sync_filter(v, v.uri().as_deref().unwrap_or(""));
            browser::post(move |b| b.on_loading(id, true));
        }
        LoadEvent::Committed => {
            inject_cosmetic(v);
            browser::post(move |b| b.on_history(id));
        }
        LoadEvent::Finished => {
            let ok = !f2.get();
            browser::post(move |b| b.on_nav_completed(id, ok));
        }
        _ => {}
    });
    let f3 = failed.clone();
    web.connect_load_failed(move |_, _, _, _| {
        f3.set(true);
        false
    });

    // window.open / hedefi _blank olan bağlantılar → yeni sekme. WebKit yeni görünümü hemen ister.
    web.connect_create(move |v, action| {
        let url = action.request().and_then(|r| r.uri()).map(|u| u.to_string()).unwrap_or_default();
        let background =
            action.mouse_button() == 2 || action.modifiers() & gtk::gdk::ModifierType::CONTROL_MASK.bits() != 0;
        let popup_view = WebView::builder().related_view(v).build();
        let popup = Popup { view: popup_view.clone() };
        browser::post(move |b| b.on_new_window(id, url, background, popup));
        Some(popup_view.upcast())
    });

    // Orta tık / Ctrl+tık ile bağlantı: arka planda yeni sekme.
    web.connect_decide_policy(move |_, decision, kind| {
        if kind != PolicyDecisionType::NavigationAction {
            return false;
        }
        let Some(nav) = decision.downcast_ref::<NavigationPolicyDecision>() else { return false };
        let Some(action) = nav.navigation_action() else { return false };
        let ctrl = action.modifiers() & gtk::gdk::ModifierType::CONTROL_MASK.bits() != 0;
        if action.navigation_type() == NavigationType::LinkClicked && (action.mouse_button() == 2 || ctrl) {
            if let Some(url) = action.request().and_then(|r| r.uri()) {
                let url = url.to_string();
                browser::post(move |b| {
                    let ws = b.workspace_of(id);
                    b.create_tab(Some(url), ws, false, true);
                });
            }
            decision.ignore();
            return true;
        }
        false
    });

    web.connect_close(move |_| browser::post(move |b| b.on_close_requested(id)));
    web.connect_enter_fullscreen(move |_| {
        browser::post(move |b| b.on_fullscreen(id, true));
        false
    });
    web.connect_leave_fullscreen(move |_| {
        browser::post(move |b| b.on_fullscreen(id, false));
        false
    });

    // Favicon: baytlar WebKit'in kendi önbelleğinden; kabuk siteye ayrıca istek atmaz.
    web.connect_favicon_notify(move |v| {
        let data = v.favicon().and_then(|s| png_data_url(&s));
        browser::post(move |b| b.on_favicon(id, data));
    });

    let audio = move |v: &WebView| {
        let (audible, muted) = (v.is_playing_audio(), v.is_muted());
        browser::post(move |b| b.on_audio(id, audible, muted));
    };
    web.connect_is_playing_audio_notify(audio);
    web.connect_is_muted_notify(audio);

    // Bölünmüş görünümde tıklanan bölme aktif sekme olur.
    web.connect_focus_in_event(move |_, _| {
        browser::post(move |b| b.on_view_focused(id));
        glib::Propagation::Proceed
    });

    // Sayfa odaktayken kısayollar: config'teki tabloyla eşleşirse sayfaya iletilmez.
    // GTK3 tuş olaylarında "tekrar" bilgisi yok: basılı tuşlar görünüm başına tutulur. Kısayol odağı başka yere
    // taşırsa (Ctrl+T, Ctrl+W) bırakma olayı buraya gelmez; odak çıkınca liste temizlenir, yoksa aynı kısayol
    // bir sonraki sefer "basılı tutuluyor" sanılıp yutulurdu.
    let held: Rc<RefCell<std::collections::HashSet<u32>>> = Rc::default();
    let (held_press, held_release, held_focus) = (held.clone(), held.clone(), held);
    web.connect_focus_out_event(move |_, _| {
        held_focus.borrow_mut().clear();
        glib::Propagation::Proceed
    });
    let app_keys = app.clone();
    web.connect_key_press_event(move |_, ev| {
        let state = ev.state();
        let ctrl = state.contains(gtk::gdk::ModifierType::CONTROL_MASK);
        let alt = state.contains(gtk::gdk::ModifierType::MOD1_MASK);
        let shift = state.contains(gtk::gdk::ModifierType::SHIFT_MASK);
        let meta = state.contains(gtk::gdk::ModifierType::SUPER_MASK);
        let Some(vk) = vk_from_keyval(ev.keyval()) else { return glib::Propagation::Proceed };
        let repeat = !held_press.borrow_mut().insert(vk);
        // Değiştiricisiz tuşlar (F-tuşları hariç) sayfada yazmayı bozmasın.
        if !(ctrl || alt || meta) && !(0x70..=0x87).contains(&vk) {
            return glib::Propagation::Proceed;
        }
        let Some(combo) = keys::combo(ctrl, alt, shift, meta, vk) else { return glib::Propagation::Proceed };
        let Some(action) = keys::lookup(&combo) else { return glib::Propagation::Proceed };
        if !repeat || action == "tab.next" || action == "tab.prev" {
            let _ = app_keys.emit("action", serde_json::json!({ "action": action }));
        }
        glib::Propagation::Stop
    });
    web.connect_key_release_event(move |_, ev| {
        if let Some(vk) = vk_from_keyval(ev.keyval()) {
            held_release.borrow_mut().remove(&vk);
        }
        glib::Propagation::Proceed
    });

    // Burp/ZAP gibi araya giren proxy'lerin sertifikası: yalnızca alan "proxy" modundayken ve kullanıcı bu alan
    // için açıkça izin verdiyse kabul edilir. Diğer her durumda WebKit'in hata sayfası kalır.
    let ws_cert = ws.to_string();
    let ctx = env.ctx.clone();
    web.connect_load_failed_with_tls_errors(move |v, uri, cert, _| {
        if !crate::net::get().allows_cert_errors(&ws_cert) {
            return false;
        }
        let Some(host) = glib::Uri::parse(uri, glib::UriFlags::NONE).ok().and_then(|u| u.host()) else { return false };
        ctx.allow_tls_certificate_for_host(cert, &host);
        v.load_uri(uri);
        true
    });

    // Sağ tık: seçili metni kodçözücüye gönder.
    let label = if cfg.general.language == "en" { "Send to decoder" } else { "Kodçözücüye gönder" };
    web.connect_context_menu(move |v, menu, _, hit| {
        if !hit.context_is_selection() {
            return false;
        }
        let action = gio::SimpleAction::new("kuzgun-decoder", None);
        let view = v.clone();
        action.connect_activate(move |_, _| {
            view.evaluate_javascript("window.getSelection().toString()", None, None, None::<&gio::Cancellable>, |r| {
                if let Ok(val) = r {
                    let text = val.to_str().to_string();
                    browser::post(move |b| b.open_tool("decoder", text));
                }
            });
        });
        menu.append(&ContextMenuItem::new_separator());
        menu.append(&ContextMenuItem::from_gaction(&action, label, None));
        false
    });

    let fp = cfg.privacy.fingerprint_noise.then(|| {
        UserScript::new(
            &FINGERPRINT_JS
                .replace("__KUZGUN_SEED__", &fp_seed.to_string())
                .replace("__KUZGUN_GL__", if env.tor { GL_TOR } else { GL_LINUX }),
            UserContentInjectedFrames::AllFrames,
            UserScriptInjectionTime::Start,
            &[],
            &[],
        )
    });
    let tor = env.tor.then(|| {
        UserScript::new(TOR_IDENTITY_JS, UserContentInjectedFrames::AllFrames, UserScriptInjectionTime::Start, &[], &[])
    });
    // Araç paneli (Ağ / Sertifika / Depolama): CDP yerine WebKit API'leri.
    let dt = crate::devtools_gtk::new();
    crate::devtools_gtk::attach(&web, id, app.clone(), dt.clone());
    let view = View { web, visible: false, fp, tor, dt };
    view.apply_userscripts(&crate::userscripts::build_scripts());
    view.apply_settings(cfg);
    Ok(view)
}

/// Görünümün içerik engelleyicisini sayfaya göre açar/kapatır (site istisnası, genel ayar).
fn sync_filter(v: &WebView, page: &str) {
    let Some(ucm) = v.user_content_manager() else { return };
    FILTER.with(|c| {
        let Some(f) = c.borrow().clone() else { return };
        let generation = FILTER_GEN.with(|g| g.get());
        let want = if adblock::active_for(page) { generation } else { 0 };
        // Yöneticiye şu an bağlı filtre. Yalnızca değişince dokunulur: yükleme sürerken filtre değiştirmek
        // WebKit'te başlamış gezinmeyi iptal eder ("Operation was cancelled").
        let current = unsafe { ucm.data::<usize>(FILTER_KEY).map(|p| *p.as_ref()).unwrap_or(0) };
        if current == want {
            return;
        }
        if current != 0 {
            // Kimlikle kaldır: eski filtre nesnesi çoktan serbest bırakılmış olabilir.
            ucm.remove_filter_by_id(FILTER_ID.to_str().unwrap_or_default());
        }
        if want != 0 {
            unsafe { ffi::webkit_user_content_manager_add_filter(ucm_ptr(&ucm), f.0) };
        }
        unsafe { ucm.set_data(FILTER_KEY, want) };
    });
}

/// Kozmetik filtreler: sayfaya özel reklam alanlarını gizle (belge oluşturulunca, DOM hazır olduğunda).
fn inject_cosmetic(v: &WebView) {
    let page = v.uri().map(|u| u.to_string()).unwrap_or_default();
    if !adblock::active_for(&page) {
        return;
    }
    if let Some(css) = adblock::cosmetic_css(&page) {
        let js = format!(
            "(()=>{{const a=()=>{{const s=document.createElement('style');s.textContent={};(document.head||document.documentElement).appendChild(s)}};if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',a,{{once:true}});else a()}})()",
            serde_json::to_string(&css).unwrap_or_default()
        );
        v.evaluate_javascript(&js, None, None, None::<&gio::Cancellable>, |_| {});
    }
}

// ─────────────────────────────── açılır pencere ───────────────────────────────

/// window.open ile oluşturulmuş, henüz sekmeye bağlanmamış görünüm.
pub struct Popup {
    view: WebView,
}

impl Popup {
    /// `Some`: görünüm sekmeye bağlandı. `None`: istek iptal (görünüm kapatılır).
    pub fn complete(self, view: Option<&View>) {
        if view.is_none() {
            detach(&self.view);
        }
    }
}

// ─────────────────────────────── sekme görünümü ───────────────────────────────

pub struct View {
    pub web: WebView,
    pub visible: bool,
    fp: Option<UserScript>,
    /// Tor alanında platform gizleme betiği.
    tor: Option<UserScript>,
    /// Araç paneli durumu (bkz. devtools_gtk.rs).
    dt: crate::devtools_gtk::Shared,
}

impl View {
    pub fn apply_settings(&self, cfg: &Config) {
        // Başlık kuralları değişmiş olabilir: alanın web süreçlerindeki eklentiye bildir.
        if let Some(ctx) = self.web.context() {
            ctx.send_message_to_all_extensions(&UserMessage::new("kuzgun-rules", Some(&rules_variant())));
        }
        if let Some(m) = self.web.website_data_manager() {
            m.set_itp_enabled(cfg.privacy.tracking_prevention != "none");
        }
        let page = self.web.uri().map(|u| u.to_string()).unwrap_or_default();
        sync_filter(&self.web, &page);
    }

    pub fn set_visible(&mut self, v: bool) {
        if v {
            self.web.show();
        } else {
            self.web.hide();
        }
        self.visible = v;
    }

    pub fn set_bounds(&self, r: RECT) {
        let (x, y, w, h) = logical(r, scale_of(&self.web));
        if let Some(fixed) = self.web.parent().and_then(|p| p.downcast::<gtk::Fixed>().ok()) {
            fixed.move_(&self.web, x, y);
        }
        self.web.set_size_request(w.max(1), h.max(1));
    }

    pub fn set_memory_low(&self, _low: bool) {}

    pub fn navigate(&self, url: &str) {
        self.web.load_uri(url);
    }

    pub fn can_back(&self) -> bool {
        self.web.can_go_back()
    }

    pub fn can_forward(&self) -> bool {
        self.web.can_go_forward()
    }

    pub fn back(&self) {
        self.web.go_back();
    }

    pub fn forward(&self) {
        self.web.go_forward();
    }

    pub fn reload(&self) {
        self.web.reload();
    }

    pub fn hard_reload(&self) {
        self.web.reload_bypass_cache();
    }

    pub fn stop(&self) {
        self.web.stop_loading();
    }

    pub fn devtools(&self) {
        if let Some(i) = self.web.inspector() {
            i.show();
        }
    }

    pub fn zoom(&self, delta: Option<f64>) {
        let next = match delta {
            Some(d) => (self.web.zoom_level() + d).clamp(0.25, 5.0),
            None => 1.0,
        };
        self.web.set_zoom_level(next);
    }

    pub fn set_muted(&self, muted: bool) {
        self.web.set_is_muted(muted);
    }

    /// WebKitGTK'de sekme dondurma yok: hiçbir şey yapılmaz, sekme süre dolunca bellekten atılır.
    /// (Sonuç bildirilmez: zamanlayıcı her turda yeniden dener, bildirim kabuğa boşuna olay gönderirdi.)
    pub fn try_suspend(&self, _id: u64) {}

    /// Sayfanın görünen kısmının anlık görüntüsü (data URL).
    pub fn capture(&self, done: Box<dyn FnOnce(Option<String>) + Send>) {
        self.web.snapshot(SnapshotRegion::Visible, SnapshotOptions::NONE, None::<&gio::Cancellable>, move |r| {
            done(r.ok().and_then(|s| png_data_url(&s)));
        });
    }

    pub fn user_agent(&self) -> Option<String> {
        WebViewExt::settings(&self.web).and_then(|s| s.user_agent()).map(|u| u.to_string())
    }

    /// Araç panelinin CDP çağrısı: kullandığı yöntemler WebKit API'leriyle karşılanır (devtools_gtk.rs).
    pub fn cdp_call(
        &self,
        method: &str,
        params: &str,
        done: Box<dyn FnOnce(std::result::Result<String, String>) + Send>,
    ) {
        crate::devtools_gtk::call(&self.web, &self.dt, method, params, done);
    }

    pub fn cdp_subscribe(&self, app: &AppHandle, id: u64, events: &[String]) {
        let on = events.iter().any(|e| e.starts_with("Network.") || e.starts_with("Security."));
        self.dt.set_subscribed(on);
        if on {
            // CDP'de Security.enable o anki durumu hemen bildirir.
            crate::devtools_gtk::emit_security(&self.web, id, app);
        }
    }

    pub fn cdp_unsubscribe(&self) {
        self.dt.set_subscribed(false);
    }

    /// Kullanıcı betiklerini yeniler (bir sonraki sayfa yüklemesinde geçerli).
    pub fn apply_userscripts(&self, scripts: &[String]) {
        let Some(ucm) = self.web.user_content_manager() else { return };
        ucm.remove_all_scripts();
        if let Some(tor) = &self.tor {
            ucm.add_script(tor);
        }
        if let Some(fp) = &self.fp {
            ucm.add_script(fp);
        }
        for code in scripts {
            ucm.add_script(&UserScript::new(
                code,
                UserContentInjectedFrames::TopFrame,
                UserScriptInjectionTime::Start,
                &[],
                &[],
            ));
        }
    }

    // ───────────── eklentiler: WebKitGTK'de Chromium eklentisi yok ─────────────

    pub fn ext_list(&self, done: Box<dyn FnOnce(std::result::Result<Vec<(String, String, bool)>, String>) + Send>) {
        done(Err("unsupported_on_linux".into()));
    }

    pub fn ext_add(&self, _path: &str, done: Box<dyn FnOnce(std::result::Result<(String, String), String>) + Send>) {
        done(Err("unsupported_on_linux".into()));
    }

    pub fn ext_update(
        &self,
        _id: String,
        _enable: Option<bool>,
        done: Box<dyn FnOnce(std::result::Result<(), String>) + Send>,
    ) {
        done(Err("unsupported_on_linux".into()));
    }

    pub fn focus(&self) {
        self.web.grab_focus();
    }

    pub fn notify_parent_moved(&self) {}

    pub fn close(self) {
        // Drop kapatır.
    }
}

impl Drop for View {
    fn drop(&mut self) {
        detach(&self.web);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tor_identity_is_consistent_safari_on_mac() {
        assert!(TOR_USER_AGENT.contains("Macintosh") && TOR_USER_AGENT.contains("Safari/605.1.15"));
        assert!(!TOR_USER_AGENT.contains("Linux") && !TOR_USER_AGENT.contains("Chrome"));
        assert!(TOR_IDENTITY_JS.contains("\"MacIntel\""), "platform kimlikteki Mac ile uyuşmalı");
        assert!(TOR_IDENTITY_JS.contains("Apple GPU"), "WebGL çizicisi Safari'deki gibi olmalı");
    }

    #[test]
    fn languages_hide_locale_in_tor() {
        assert_eq!(languages("tr", true), vec!["en-US", "en"]);
        assert_eq!(languages("tr", false)[0], "tr-TR");
        assert_eq!(languages("en", false), vec!["en-US", "en"]);
    }

    #[test]
    fn physical_to_logical() {
        let r = RECT { left: 100, top: 50, right: 900, bottom: 650 };
        assert_eq!(logical(r, 2.0), (50, 25, 400, 300));
        assert_eq!(logical(r, 1.0), (100, 50, 800, 600));
    }
}
