//! WebView2 ile doğrudan konuşan katman (yalnızca Windows).
//!
//! Sekmeler Tauri webview'i DEĞİL, ham WebView2 kontrolcüleridir:
//!  * Web sayfalarına hiçbir Tauri/IPC betiği enjekte edilmez (parmak izi ve saldırı yüzeyi yok).
//!  * Çalışma alanı başına ayrı ortam (veri klasörü + tarayıcı argümanları) kullanılabilir.
//!  * TrySuspend, MemoryUsageTargetLevel, CDP gibi tüm API'lere erişilir.
//!
//! Kontrolcüler, kabuk webview'inin üstünde duran bir "içerik ana penceresi"nin (host) çocuklarıdır.

use crate::adblock;
use crate::browser;
use crate::config::Config;
use crate::keys;
use crate::tools;
use base64::Engine;
use std::path::Path;
use tauri::{AppHandle, Emitter};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::Com::{IStream, STREAM_SEEK_SET, StructuredStorage::CreateStreamOnHGlobal},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, w},
};

/// Tüm sekme ortamlarına verilen Chromium argümanları.
/// msWebOOUI: seçim mini menüsü, msPdfOOUI: PDF mini menüsü,
/// msSmartScreenProtection: ziyaret edilen URL'lerin Microsoft'a gönderilmesi.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";

const FINGERPRINT_JS: &str = include_str!("fingerprint.js");

type Token = i64;

// ─────────────────────────────── ortak arayüz ───────────────────────────────
// browser.rs sistemden bağımsızdır; bu adlar Linux'ta (webview_gtk.rs) WebKitGTK karşılıklarıyla tanımlıdır.

pub type Env = ICoreWebView2Environment;
pub type Controller = ICoreWebView2Controller;
pub type Error = windows::core::Error;
/// Sekme görünümlerinin üstünde durduğu içerik penceresi.
pub type Host = HWND;
/// Ana uygulama penceresi.
pub type MainWin = HWND;

/// Tor kimlik koruması ortam kurulurken mi verilir (true), yoksa sekmeye sonradan mı uygulanır (false, CDP)?
pub const TOR_PRIVACY_IN_ENV: bool = false;

/// Geçici alan ortam kurulurken mi belirlenir (true: verisi bellekte tutulur)? WebView2'de veri klasörü
/// her zaman diskte; geçici alanın klasörü bir sonraki açılışta silinir.
pub const EPHEMERAL_IN_ENV: bool = false;

pub fn env_error(msg: &str) -> Error {
    Error::new(E_FAIL, msg)
}

/// 0x8007139F: aynı veri klasöründe eski (farklı argümanlı) tarayıcı süreci henüz kapanmadı.
pub fn is_busy_error(e: &Error) -> bool {
    e.code().0 == 0x8007139Fu32 as i32
}

/// Kullanılmayacak (sekmesi kapanmış) kontrolcüyü kapatır.
pub fn discard_controller(c: Controller) {
    unsafe {
        let _ = c.Close();
    }
}

/// Açılır pencere için kontrolcü. WebView2'de normal kontrolcüden farkı yoktur: bağlantıyı `Popup::complete` kurar.
pub fn create_popup_controller(env: &Env, host: Host, id: u64, _popup: &Popup) {
    create_controller(env, host, id);
}

// ─────────────────────────────── içerik ana penceresi ───────────────────────────────

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

pub fn create_host(parent: HWND) -> windows::core::Result<HWND> {
    unsafe {
        let hinst = GetModuleHandleW(None)?;
        let class = w!("KuzgunContentHost");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(host_proc),
            hInstance: hinst.into(),
            lpszClassName: class,
            // Sayfa çizilene kadar görünen renk (#202128).
            hbrBackground: CreateSolidBrush(COLORREF(0x0028_2120)),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            w!(""),
            WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            Some(parent),
            None,
            Some(hinst.into()),
            None,
        )?;
        bring_to_top(hwnd);
        Ok(hwnd)
    }
}

pub fn bring_to_top(hwnd: HWND) {
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

pub fn place_host(host: &HWND, r: RECT, radius: i32) {
    let host = *host;
    let (w, h) = ((r.right - r.left).max(0), (r.bottom - r.top).max(0));
    unsafe {
        let _ = SetWindowPos(host, None, r.left, r.top, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        if radius > 0 {
            let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, radius * 2, radius * 2);
            // Bölgenin sahipliği sisteme geçer, silmiyoruz.
            SetWindowRgn(host, Some(rgn), true);
        } else {
            SetWindowRgn(host, None, true);
        }
    }
}

pub fn show_host(host: &HWND, show: bool) {
    let host = *host;
    unsafe {
        let _ = ShowWindow(host, if show { SW_SHOWNA } else { SW_HIDE });
    }
}

/// Klavye odağı doğrudan bu pencerede mi (hiçbir alt pencerede değil)?
pub fn has_own_focus(hwnd: &HWND) -> bool {
    unsafe { GetFocus() == *hwnd }
}

pub fn client_rect(hwnd: &HWND) -> RECT {
    let hwnd = *hwnd;
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut r);
    }
    r
}

// ─────────────────────────────── oluşturma ───────────────────────────────

pub fn create_environment(dir: &Path, lang: &str, ws: String, spec: &browser::EnvSpec) {
    let mut extra_args = if spec.native {
        crate::net::native_args(spec.block_webrtc_leak)
    } else {
        crate::net::browser_args(&spec.ports, spec.block_webrtc_leak)
    };
    // Teşhis/deneme: ek Chromium argümanları.
    if let Ok(extra) = std::env::var("KUZGUN_EXTRA_ARGS") {
        extra_args.push(' ');
        extra_args.push_str(&extra);
    }
    let _ = std::fs::create_dir_all(dir);
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        options.set_additional_browser_arguments(format!("{BROWSER_ARGS}{extra_args}"));
        options.set_language(lang.to_string());
        options.set_are_browser_extensions_enabled(true);
        options.set_enable_tracking_prevention(true);
        options.set_scroll_bar_style(COREWEBVIEW2_SCROLLBAR_STYLE_FLUENT_OVERLAY);
    }
    let ws_cb = ws.clone();
    let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |hr, env| {
        let res = hr.and_then(|_| env.ok_or_else(|| windows::core::Error::from(E_POINTER)));
        browser::post(move |b| b.on_env_ready(ws_cb, res));
        Ok(())
    }));
    let r = unsafe {
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(dir.as_os_str()),
            &ICoreWebView2EnvironmentOptions::from(options),
            &handler,
        )
    };
    if let Err(e) = r {
        browser::post(move |b| b.on_env_ready(ws, Err(e)));
    }
}

pub fn create_controller(env: &ICoreWebView2Environment, host: HWND, id: u64) {
    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |hr, c| {
        let res = hr.and_then(|_| c.ok_or_else(|| windows::core::Error::from(E_POINTER)));
        browser::post(move |b| b.on_controller_ready(id, res));
        Ok(())
    }));
    let r = unsafe { env.CreateCoreWebView2Controller(host, &handler) };
    if let Err(e) = r {
        browser::post(move |b| b.on_controller_ready(id, Err(e)));
    }
}

fn take_string(f: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut p = PWSTR::null();
    match f(&mut p) {
        Ok(()) => take_pwstr(p),
        Err(_) => String::new(),
    }
}

fn get_bool(f: impl FnOnce(*mut BOOL) -> windows::core::Result<()>) -> bool {
    let mut b = BOOL::default();
    f(&mut b).map(|_| b.as_bool()).unwrap_or(false)
}

fn read_stream(stream: &IStream) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let mut read = 0u32;
        let hr = unsafe { stream.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut read)) };
        if read == 0 {
            break;
        }
        out.extend_from_slice(&buf[..read as usize]);
        if hr.is_err() || out.len() > 256 * 1024 {
            break;
        }
    }
    out
}

fn read_stream_all(stream: &IStream) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let mut read = 0u32;
        let hr = unsafe { stream.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut read)) };
        if read == 0 {
            break;
        }
        out.extend_from_slice(&buf[..read as usize]);
        if hr.is_err() || out.len() > 32 * 1024 * 1024 {
            break;
        }
    }
    out
}

fn key_down(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(vk.0 as i32) < 0 }
}

/// Yeni oluşturulan kontrolcüyü yapılandırır ve olaylarını bağlar.
pub fn setup(
    app: &AppHandle,
    id: u64,
    controller: ICoreWebView2Controller,
    env: &ICoreWebView2Environment,
    ws: &str,
    cfg: &Config,
    fp_seed: u32,
) -> windows::core::Result<View> {
    unsafe {
        let core = controller.CoreWebView2()?;
        controller.SetIsVisible(false)?;

        let s = core.Settings()?;
        s.SetAreDevToolsEnabled(true)?;
        s.SetIsStatusBarEnabled(true)?;
        s.SetAreDefaultContextMenusEnabled(true)?;
        s.SetIsZoomControlEnabled(true)?;
        s.SetAreHostObjectsAllowed(false)?;
        s.SetIsWebMessageEnabled(false)?;

        let mut tok: Token = 0;

        core.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(s) = sender {
                    let title = take_string(|p| s.DocumentTitle(p));
                    browser::post(move |b| b.on_title(id, title));
                }
                Ok(())
            })),
            &mut tok,
        )?;

        core.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(s) = sender {
                    let url = take_string(|p| s.Source(p));
                    browser::post(move |b| b.on_source(id, url));
                }
                Ok(())
            })),
            &mut tok,
        )?;

        core.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, _| {
                browser::post(move |b| b.on_loading(id, true));
                Ok(())
            })),
            &mut tok,
        )?;

        core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                let success = args.map(|a| get_bool(|p| a.IsSuccess(p))).unwrap_or(false);
                browser::post(move |b| b.on_nav_completed(id, success));
                Ok(())
            })),
            &mut tok,
        )?;

        core.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new(move |_, _| {
                browser::post(move |b| b.on_history(id));
                Ok(())
            })),
            &mut tok,
        )?;

        // window.open / hedefi _blank olan bağlantılar / orta tık → yeni sekme.
        core.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let url = take_string(|p| a.Uri(p));
                    let background = key_down(VK_CONTROL) || key_down(VK_MBUTTON);
                    // Ertele: yeni sekmenin webview'i hazır olunca WebView2'ye "yeni pencere bu" diyeceğiz.
                    let deferral = a.GetDeferral()?;
                    let popup = Popup { args: a, deferral };
                    browser::post(move |b| b.on_new_window(id, url, background, popup));
                }
                Ok(())
            })),
            &mut tok,
        )?;

        core.add_WindowCloseRequested(
            &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                browser::post(move |b| b.on_close_requested(id));
                Ok(())
            })),
            &mut tok,
        )?;

        core.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(s) = sender {
                    let fs = get_bool(|p| s.ContainsFullScreenElement(p));
                    browser::post(move |b| b.on_fullscreen(id, fs));
                }
                Ok(())
            })),
            &mut tok,
        )?;

        // Favicon: URL'yi kabuğa vermek yerine baytları WebView2'den alıyoruz;
        // böylece kabuk siteye ayrıca istek atmaz (proxy/Tor modunda sızıntı olmaz).
        if let Ok(core15) = core.cast::<ICoreWebView2_15>() {
            core15.add_FaviconChanged(
                &FaviconChangedEventHandler::create(Box::new(move |sender, _| {
                    let Some(c15) = sender.and_then(|s| s.cast::<ICoreWebView2_15>().ok()) else { return Ok(()) };
                    let uri = take_string(|p| c15.FaviconUri(p));
                    if uri.is_empty() {
                        browser::post(move |b| b.on_favicon(id, None));
                        return Ok(());
                    }
                    c15.GetFavicon(
                        COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
                        &GetFaviconCompletedHandler::create(Box::new(move |hr, stream| {
                            let data = match (hr, stream) {
                                (Ok(()), Some(st)) => {
                                    let bytes = read_stream(&st);
                                    (!bytes.is_empty()).then(|| {
                                        format!(
                                            "data:image/png;base64,{}",
                                            base64::engine::general_purpose::STANDARD.encode(bytes)
                                        )
                                    })
                                }
                                _ => None,
                            };
                            browser::post(move |b| b.on_favicon(id, data));
                            Ok(())
                        })),
                    )?;
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        if let Ok(core8) = core.cast::<ICoreWebView2_8>() {
            let audio = move |sender: Option<ICoreWebView2>| {
                if let Some(c8) = sender.and_then(|s| s.cast::<ICoreWebView2_8>().ok()) {
                    let audible = get_bool(|p| c8.IsDocumentPlayingAudio(p));
                    let muted = get_bool(|p| c8.IsMuted(p));
                    browser::post(move |b| b.on_audio(id, audible, muted));
                }
            };
            core8.add_IsDocumentPlayingAudioChanged(
                &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |s, _| {
                    audio(s);
                    Ok(())
                })),
                &mut tok,
            )?;
            core8.add_IsMutedChanged(
                &IsMutedChangedEventHandler::create(Box::new(move |s, _| {
                    audio(s);
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Bölünmüş görünümde tıklanan bölme aktif sekme olur.
        controller.add_GotFocus(
            &FocusChangedEventHandler::create(Box::new(move |_, _| {
                browser::post(move |b| b.on_view_focused(id));
                Ok(())
            })),
            &mut tok,
        )?;

        // Sayfa odaktayken kısayollar: config'teki tabloyla eşleşirse sayfaya iletilmez.
        let app_keys = app.clone();
        controller.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                let Some(a) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                a.KeyEventKind(&mut kind)?;
                if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
                    return Ok(());
                }
                let mut vk = 0u32;
                a.VirtualKey(&mut vk)?;
                let (ctrl, alt, shift) = (key_down(VK_CONTROL), key_down(VK_MENU), key_down(VK_SHIFT));
                let meta = key_down(VK_LWIN) || key_down(VK_RWIN);
                let Some(combo) = keys::combo(ctrl, alt, shift, meta, vk) else { return Ok(()) };
                // Değiştiricisiz tuşlar (F-tuşları hariç) sayfada yazmayı bozmasın.
                if !(ctrl || alt || meta) && !(0x70..=0x87).contains(&vk) {
                    return Ok(());
                }
                if let Some(action) = keys::lookup(&combo) {
                    a.SetHandled(true)?;
                    let mut status = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
                    let _ = a.PhysicalKeyStatus(&mut status);
                    let repeat = status.WasKeyDown.as_bool();
                    // Basılı tutunca yalnızca sekme gezinmesi tekrarlansın (Ctrl+W ile toplu kapatma olmasın).
                    if !repeat || action == "tab.next" || action == "tab.prev" {
                        let _ = app_keys.emit("action", serde_json::json!({ "action": action }));
                    }
                }
                Ok(())
            })),
            &mut tok,
        )?;

        // ── Her istek: önce kullanıcının başlık kuralları, sonra reklam/izleyici engelleme ──
        let env_block = env.clone();
        core.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
                let (Some(s), Some(a)) = (sender, args) else { return Ok(()) };
                let req = a.Request()?;
                let url = take_string(|p| req.Uri(p));
                let changes = tools::changes_for(&url);
                if !changes.is_empty() {
                    let h = req.Headers()?;
                    for (name, value) in changes {
                        match value {
                            Some(v) => h.SetHeader(&HSTRING::from(name), &HSTRING::from(v))?,
                            None => h.RemoveHeader(&HSTRING::from(name))?,
                        }
                    }
                }
                let page = take_string(|p| s.Source(p));
                if !adblock::active_for(&page) {
                    return Ok(());
                }
                let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
                a.ResourceContext(&mut ctx)?;
                if adblock::should_block(&url, &page, adblock::request_type(ctx)) {
                    let resp = env_block.CreateWebResourceResponse(None, 403, w!("Blocked"), w!(""))?;
                    a.SetResponse(&resp)?;
                    browser::post(move |b| b.on_blocked(id));
                }
                Ok(())
            })),
            &mut tok,
        )?;

        // Kozmetik filtreler: sayfaya özel reklam alanlarını gizle.
        core.cast::<ICoreWebView2_2>()?.add_DOMContentLoaded(
            &DOMContentLoadedEventHandler::create(Box::new(move |sender, _| {
                let Some(s) = sender else { return Ok(()) };
                let page = take_string(|p| s.Source(p));
                if !adblock::active_for(&page) {
                    return Ok(());
                }
                if let Some(css) = adblock::cosmetic_css(&page) {
                    let js = format!(
                        "(()=>{{const s=document.createElement('style');s.textContent={};(document.head||document.documentElement).appendChild(s)}})()",
                        serde_json::to_string(&css).unwrap_or_default()
                    );
                    s.ExecuteScript(&HSTRING::from(js), &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))))?;
                }
                Ok(())
            })),
            &mut tok,
        )?;

        // Burp/ZAP gibi araya giren proxy'lerin sertifikası: yalnızca alan "proxy" modundayken ve
        // kullanıcı bu alan için açıkça izin verdiyse kabul edilir. Diğer her durumda Chromium'un uyarısı kalır.
        if let Ok(c14) = core.cast::<ICoreWebView2_14>() {
            let ws_cert = ws.to_string();
            c14.add_ServerCertificateErrorDetected(
                &ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_, args| {
                    if let Some(a) = args {
                        if crate::net::get().allows_cert_errors(&ws_cert) {
                            a.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW)?;
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Sağ tık: seçili metni kodçözücüye gönder.
        if let (Ok(c11), Ok(env9)) = (core.cast::<ICoreWebView2_11>(), env.cast::<ICoreWebView2Environment9>()) {
            let label = if cfg.general.language == "en" { "Send to decoder" } else { "Kodçözücüye gönder" };
            let label = HSTRING::from(label);
            c11.add_ContextMenuRequested(
                &ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(a) = args else { return Ok(()) };
                    let target = a.ContextMenuTarget()?;
                    if !get_bool(|p| target.HasSelection(p)) {
                        return Ok(());
                    }
                    let text = take_string(|p| target.SelectionText(p));
                    let item = env9.CreateContextMenuItem(&label, None, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND)?;
                    let mut t2 = 0i64;
                    item.add_CustomItemSelected(
                        &CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                            let text = text.clone();
                            browser::post(move |b| b.open_tool("decoder", text));
                            Ok(())
                        })),
                        &mut t2,
                    )?;
                    let items = a.MenuItems()?;
                    let mut count = 0u32;
                    items.Count(&mut count)?;
                    items.InsertValueAtIndex(count, &item)?;
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Parmak izi gürültüsü: her belge (ve çerçeve) oluşturulurken, sayfa betiklerinden önce çalışır.
        if cfg.privacy.fingerprint_noise {
            // Chromium (WebView2): Windows'taki Chrome/Edge'in genel değerleri.
            let script = FINGERPRINT_JS
                .replace("__KUZGUN_SEED__", &fp_seed.to_string())
                .replace("__KUZGUN_GL__", r#"{"37445":"Google Inc.","37446":"ANGLE (Generic, Direct3D11)"}"#);
            core.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(script),
                &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(()))),
            )?;
        }

        let view = View {
            controller,
            core,
            visible: false,
            filter_on: std::cell::Cell::new(false),
            cdp: std::cell::RefCell::new(vec![]),
            user_ids: std::rc::Rc::new(std::cell::RefCell::new(vec![])),
        };
        view.apply_userscripts(&crate::userscripts::build_scripts());
        view.apply_settings(cfg);
        Ok(view)
    }
}

// ─────────────────────────────── açılır pencere ───────────────────────────────

/// Bekleyen window.open isteği. `complete` mutlaka bir kez çağrılmalı.
pub struct Popup {
    args: ICoreWebView2NewWindowRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}

impl Popup {
    /// `Some(view)`: isteği bu görünümle karşıla. `None`: isteği iptal et (pencere açılmaz).
    pub fn complete(self, view: Option<&View>) {
        unsafe {
            match view {
                Some(v) => {
                    let _ = self.args.SetNewWindow(&v.core);
                }
                None => {
                    let _ = self.args.SetHandled(true);
                }
            }
            let _ = self.deferral.Complete();
        }
    }
}

// ─────────────────────────────── sekme görünümü ───────────────────────────────

pub struct View {
    pub controller: ICoreWebView2Controller,
    pub core: ICoreWebView2,
    pub visible: bool,
    /// İstek yakalama filtresi ekli mi (engelleyici kapalıyken istek başına maliyet olmasın).
    filter_on: std::cell::Cell<bool>,
    /// Abone olunan DevTools protokolü olayları (araç paneli açıkken).
    cdp: std::cell::RefCell<Vec<(ICoreWebView2DevToolsProtocolEventReceiver, i64)>>,
    /// Enjekte edilmiş kullanıcı betiklerinin WebView2 kimlikleri (değişince kaldırılıp yeniden eklenir).
    user_ids: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
}

impl View {
    pub fn apply_settings(&self, cfg: &Config) {
        unsafe {
            if let Ok(s4) = self.core.Settings().and_then(|s| s.cast::<ICoreWebView2Settings4>()) {
                let _ = s4.SetIsPasswordAutosaveEnabled(cfg.general.save_passwords);
                let _ = s4.SetIsGeneralAutofillEnabled(cfg.general.autofill);
            }

            let want = cfg.privacy.adblock || tools::has_active_rules();
            if want != self.filter_on.get() {
                let r = if want {
                    self.core.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)
                } else {
                    self.core.RemoveWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)
                };
                if r.is_ok() {
                    self.filter_on.set(want);
                }
            }

            let level = match cfg.privacy.tracking_prevention.as_str() {
                "none" => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_NONE,
                "basic" => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BASIC,
                "balanced" => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED,
                _ => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT,
            };
            if let Ok(p3) = self
                .core
                .cast::<ICoreWebView2_13>()
                .and_then(|c| c.Profile())
                .and_then(|p| p.cast::<ICoreWebView2Profile3>())
            {
                let _ = p3.SetPreferredTrackingPreventionLevel(level);
            }
        }
    }

    pub fn set_visible(&mut self, v: bool) {
        unsafe {
            let _ = self.controller.SetIsVisible(v);
        }
        self.visible = v;
    }

    pub fn set_bounds(&self, r: RECT) {
        unsafe {
            let _ = self.controller.SetBounds(r);
        }
    }

    pub fn set_memory_low(&self, low: bool) {
        unsafe {
            if let Ok(c19) = self.core.cast::<ICoreWebView2_19>() {
                let level = if low {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                };
                let _ = c19.SetMemoryUsageTargetLevel(level);
            }
        }
    }

    pub fn navigate(&self, url: &str) {
        unsafe {
            if let Err(e) = self.core.Navigate(&HSTRING::from(url)) {
                eprintln!("[kuzgun] gezinme başarısız: {e}");
            }
        }
    }

    pub fn can_back(&self) -> bool {
        get_bool(|p| unsafe { self.core.CanGoBack(p) })
    }

    pub fn can_forward(&self) -> bool {
        get_bool(|p| unsafe { self.core.CanGoForward(p) })
    }

    pub fn back(&self) {
        unsafe {
            let _ = self.core.GoBack();
        }
    }

    pub fn forward(&self) {
        unsafe {
            let _ = self.core.GoForward();
        }
    }

    pub fn reload(&self) {
        unsafe {
            let _ = self.core.Reload();
        }
    }

    /// Önbelleği atlayarak yenile (Chrome DevTools Protocol üzerinden).
    pub fn hard_reload(&self) {
        unsafe {
            let _ = self.core.CallDevToolsProtocolMethod(
                w!("Page.reload"),
                w!(r#"{"ignoreCache":true}"#),
                &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
            );
        }
    }

    pub fn stop(&self) {
        unsafe {
            let _ = self.core.Stop();
        }
    }

    pub fn devtools(&self) {
        unsafe {
            let _ = self.core.OpenDevToolsWindow();
        }
    }

    pub fn zoom(&self, delta: Option<f64>) {
        unsafe {
            let mut z = 1.0f64;
            let _ = self.controller.ZoomFactor(&mut z);
            let next = match delta {
                Some(d) => (z + d).clamp(0.25, 5.0),
                None => 1.0,
            };
            let _ = self.controller.SetZoomFactor(next);
        }
    }

    pub fn set_muted(&self, muted: bool) {
        unsafe {
            if let Ok(c8) = self.core.cast::<ICoreWebView2_8>() {
                let _ = c8.SetIsMuted(muted);
            }
        }
    }

    pub fn try_suspend(&self, id: u64) {
        unsafe {
            if let Ok(c3) = self.core.cast::<ICoreWebView2_3>() {
                let _ = c3.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(move |hr, ok| {
                    let ok = hr.is_ok() && ok;
                    browser::post(move |b| b.on_suspended(id, ok));
                    Ok(())
                })));
            }
        }
    }

    /// Sayfanın JPEG anlık görüntüsünü data URL olarak verir.
    pub fn capture(&self, done: Box<dyn FnOnce(Option<String>) + Send>) {
        let stream = match unsafe { CreateStreamOnHGlobal(HGLOBAL::default(), true) } {
            Ok(s) => s,
            Err(_) => return done(None),
        };
        let st = stream.clone();
        let handler = CapturePreviewCompletedHandler::create(Box::new(move |hr| {
            let data = hr.ok().and_then(|_| {
                unsafe { st.Seek(0, STREAM_SEEK_SET, None).ok()? };
                let bytes = read_stream_all(&st);
                (!bytes.is_empty()).then(|| {
                    format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
                })
            });
            done(data);
            Ok(())
        }));
        unsafe {
            let _ = self.core.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG, &stream, &handler);
        }
    }

    /// Sayfanın gerçek kullanıcı ajanı (WebView2 ayarlarından).
    pub fn user_agent(&self) -> Option<String> {
        unsafe {
            let s2 = self.core.Settings().ok()?.cast::<ICoreWebView2Settings2>().ok()?;
            let mut p = windows::core::PWSTR::null();
            s2.UserAgent(&mut p).ok()?;
            let ua = p.to_string().ok();
            windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
            ua
        }
    }

    /// Chrome DevTools Protocol yöntemi çağırır; sonuç JSON metni olarak döner.
    pub fn cdp_call(
        &self,
        method: &str,
        params: &str,
        done: Box<dyn FnOnce(std::result::Result<String, String>) + Send>,
    ) {
        let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, json| {
            done(hr.map(|_| json).map_err(|e| e.message().to_string()));
            Ok(())
        }));
        let r =
            unsafe { self.core.CallDevToolsProtocolMethod(&HSTRING::from(method), &HSTRING::from(params), &handler) };
        if let Err(e) = r {
            eprintln!("[kuzgun] CDP çağrısı başarısız ({method}): {e}");
        }
    }

    /// Verilen CDP olaylarına abone olur; her olay kabuğa "cdp-event" olarak gider.
    pub fn cdp_subscribe(&self, app: &AppHandle, id: u64, events: &[String]) {
        self.cdp_unsubscribe();
        let mut subs = self.cdp.borrow_mut();
        for ev in events {
            let Ok(recv) = (unsafe { self.core.GetDevToolsProtocolEventReceiver(&HSTRING::from(ev.as_str())) }) else {
                continue;
            };
            let app = app.clone();
            let name = ev.clone();
            let mut tok: Token = 0;
            let ok = unsafe {
                recv.add_DevToolsProtocolEventReceived(
                    &DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
                        if let Some(a) = args {
                            let params = take_string(|p| a.ParameterObjectAsJson(p));
                            let _ = app
                                .emit("cdp-event", serde_json::json!({ "tab": id, "event": name, "params": params }));
                        }
                        Ok(())
                    })),
                    &mut tok,
                )
            };
            if ok.is_ok() {
                subs.push((recv, tok));
            }
        }
    }

    pub fn cdp_unsubscribe(&self) {
        for (recv, tok) in self.cdp.borrow_mut().drain(..) {
            unsafe {
                let _ = recv.remove_DevToolsProtocolEventReceived(tok);
            }
        }
    }

    /// Kullanıcı betiklerini yeniler: eskileri kaldırır, yenileri ekler (bir sonraki sayfa yüklemesinde geçerli).
    pub fn apply_userscripts(&self, scripts: &[String]) {
        for id in self.user_ids.borrow_mut().drain(..) {
            unsafe {
                let _ = self.core.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(id));
            }
        }
        for code in scripts {
            let ids = self.user_ids.clone();
            let handler = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |hr, id| {
                if hr.is_ok() {
                    ids.borrow_mut().push(id);
                }
                Ok(())
            }));
            unsafe {
                let _ = self.core.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(code.as_str()), &handler);
            }
        }
    }

    // ───────────── eklentiler ─────────────

    fn profile7(&self) -> Option<ICoreWebView2Profile7> {
        unsafe { self.core.cast::<ICoreWebView2_13>().ok()?.Profile().ok()?.cast().ok() }
    }

    /// Profildeki eklentiler: (kimlik, ad, etkin mi).
    pub fn ext_list(&self, done: Box<dyn FnOnce(std::result::Result<Vec<(String, String, bool)>, String>) + Send>) {
        let Some(p7) = self.profile7() else { return done(Err("eklenti API'si yok (WebView2 sürümü eski)".into())) };
        let handler = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |hr, list| {
            let res = hr.map_err(|e| e.message().to_string()).and_then(|_| {
                let list = list.ok_or("liste yok")?;
                let mut n = 0u32;
                unsafe { list.Count(&mut n) }.map_err(|e| e.message().to_string())?;
                let mut out = vec![];
                for i in 0..n {
                    let Ok(e) = (unsafe { list.GetValueAtIndex(i) }) else { continue };
                    let id = take_string(|p| unsafe { e.Id(p) });
                    let name = take_string(|p| unsafe { e.Name(p) });
                    let enabled = get_bool(|p| unsafe { e.IsEnabled(p) });
                    out.push((id, name, enabled));
                }
                Ok(out)
            });
            done(res);
            Ok(())
        }));
        if let Err(e) = unsafe { p7.GetBrowserExtensions(&handler) } {
            eprintln!("[kuzgun] eklenti listesi alınamadı: {e}");
        }
    }

    /// Paketlenmemiş eklentiyi kurar; (kimlik, ad) döner.
    pub fn ext_add(&self, path: &str, done: Box<dyn FnOnce(std::result::Result<(String, String), String>) + Send>) {
        let Some(p7) = self.profile7() else { return done(Err("eklenti API'si yok".into())) };
        let handler = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |hr, ext| {
            let res = hr.map_err(|e| e.message().to_string()).and_then(|_| {
                let e = ext.ok_or("eklenti dönmedi")?;
                Ok((take_string(|p| unsafe { e.Id(p) }), take_string(|p| unsafe { e.Name(p) })))
            });
            done(res);
            Ok(())
        }));
        if let Err(e) = unsafe { p7.AddBrowserExtension(&HSTRING::from(path), &handler) } {
            eprintln!("[kuzgun] eklenti kurulamadı: {e}");
        }
    }

    /// Kimliği verilen eklentiyi kaldırır (`enable` None) ya da etkinleştirir/kapatır.
    pub fn ext_update(
        &self,
        id: String,
        enable: Option<bool>,
        done: Box<dyn FnOnce(std::result::Result<(), String>) + Send>,
    ) {
        let Some(p7) = self.profile7() else { return done(Err("eklenti API'si yok".into())) };
        let handler = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |hr, list| {
            let found = hr.ok().and(list).and_then(|list| {
                let mut n = 0u32;
                unsafe { list.Count(&mut n) }.ok()?;
                (0..n)
                    .filter_map(|i| unsafe { list.GetValueAtIndex(i) }.ok())
                    .find(|e| take_string(|p| unsafe { e.Id(p) }) == id)
            });
            let Some(e) = found else {
                done(Err("eklenti bulunamadı".into()));
                return Ok(());
            };
            let r = unsafe {
                match enable {
                    Some(on) => e.Enable(on, &BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(())))),
                    None => e.Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(|_| Ok(())))),
                }
            };
            done(r.map_err(|e| e.message().to_string()));
            Ok(())
        }));
        if let Err(e) = unsafe { p7.GetBrowserExtensions(&handler) } {
            eprintln!("[kuzgun] eklenti güncellenemedi: {e}");
        }
    }

    pub fn focus(&self) {
        unsafe {
            let _ = self.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }

    pub fn notify_parent_moved(&self) {
        unsafe {
            let _ = self.controller.NotifyParentWindowPositionChanged();
        }
    }

    pub fn close(self) {
        // Drop kapatır.
    }
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            let _ = self.controller.Close();
        }
    }
}
