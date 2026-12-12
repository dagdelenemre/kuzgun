mod adblock;
mod browser;
mod commands;
mod config;
mod crypto;
#[cfg_attr(not(windows), path = "defaultbrowser_linux.rs")]
mod defaultbrowser;
mod ext;
mod instance;
mod keys;
mod launch;
mod logfile;
mod net;
mod plugins;
mod rect;
#[cfg(windows)]
mod shellicon;
mod split;
mod store;
mod term;
mod tools;
mod torprivacy;
mod updater;
mod userscripts;
// Sekme motoru: Windows'ta WebView2, Linux'ta WebKitGTK. İkisi de aynı adları sunar.
#[cfg_attr(target_os = "linux", path = "webview_gtk.rs")]
mod webview;
mod windowstate;

use std::sync::Mutex;
use std::time::Duration;
use tauri::window::{Effect, EffectsBuilder};
use tauri::{LogicalPosition, Manager, RunEvent, WebviewBuilder, WebviewUrl, Window, WindowEvent};

/// Kabuk ve katman webview'leri yalnızca uygulamanın kendi sayfalarında kalabilir.
pub fn is_app_url(url: &tauri::Url) -> bool {
    matches!(url.scheme(), "tauri" | "ipc")
        || matches!(url.host_str(), Some("localhost" | "tauri.localhost" | "127.0.0.1"))
}

pub fn apply_backdrop(win: &Window, kind: &str) {
    let effect = match kind {
        "mica" => Some(Effect::Mica),
        "acrylic" => Some(Effect::Acrylic),
        "tabbed" => Some(Effect::Tabbed),
        _ => None,
    };
    let _ = match effect {
        Some(e) => win.set_effects(EffectsBuilder::new().effect(e).build()),
        None => win.set_effects(None),
    };
}

struct WatcherHolder(#[allow(dead_code)] Mutex<Option<notify::RecommendedWatcher>>);

fn reload_config(app: &tauri::AppHandle) {
    browser::dispatch(app, |b| {
        use tauri::Emitter;
        match std::fs::read_to_string(b.paths.config_file()).map_err(|e| e.to_string()).and_then(|t| config::parse(&t))
        {
            Ok(cfg) => b.apply_config(cfg),
            Err(e) => {
                eprintln!("[kuzgun] config.toml hatalı: {e}");
                let _ = b.app.emit("config-error", e);
            }
        }
    });
}

fn start_watcher(app: &tauri::AppHandle, paths: &config::Paths) -> Option<notify::RecommendedWatcher> {
    use notify::{RecursiveMode, Watcher};
    let handle = app.clone();
    let scripts_dir = paths.scripts_dir();
    let scripts_dir2 = scripts_dir.clone();
    let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(ev) = res else { return };
        // Linux (inotify) dosya okunduğunda da olay gönderir: ayarı yeniden okumak yeni bir olay doğurur ve
        // sonsuz döngüye girer. Yalnızca oluşturma, değiştirme ve silme ilgilendirir.
        if matches!(ev.kind, notify::EventKind::Access(_)) {
            return;
        }
        // Betik klasörü: dosyaları yeniden oku, sekmelere yenilerini ver.
        if ev.paths.iter().any(|p| p.parent() == Some(scripts_dir2.as_path())) {
            userscripts::load(&scripts_dir2);
            browser::dispatch(&handle, |b| b.refresh_userscripts());
            return;
        }
        let relevant = ev
            .paths
            .iter()
            .any(|p| p.file_name().is_some_and(|n| n == "config.toml") || p.extension().is_some_and(|e| e == "css"));
        if relevant {
            reload_config(&handle);
        }
    })
    .ok()?;
    w.watch(&paths.config_dir, RecursiveMode::NonRecursive).ok()?;
    let _ = w.watch(&paths.themes_dir(), RecursiveMode::NonRecursive);
    let _ = std::fs::create_dir_all(&scripts_dir);
    let _ = w.watch(&scripts_dir, RecursiveMode::NonRecursive);
    Some(w)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            // KUZGUN_PROFILE_DIR: tüm veriyi tek klasörde tutan ayrı profil (taşınabilir kullanım, testler).
            let profile = std::env::var_os("KUZGUN_PROFILE_DIR").map(std::path::PathBuf::from);
            let paths = match &profile {
                Some(p) => config::Paths { config_dir: p.join("config"), data_dir: p.join("data") },
                None => config::Paths {
                    config_dir: app.path().app_config_dir()?,
                    data_dir: app.path().app_local_data_dir()?,
                },
            };
            logfile::init(&paths.data_dir);
            #[cfg(not(windows))]
            crypto::set_key_dir(paths.data_dir.clone());
            // Windows'tan gelen adresler (varsayılan tarayıcıyken tıklanan bağlantılar, .html dosyaları).
            let start_urls = launch::urls_from_args(std::env::args().skip(1));
            let pipe = launch::pipe_name(&paths.data_dir);
            // Aynı profilde ikinci kopya: adresleri açık olana ilet, onu öne getir ve çık.
            if !instance::acquire(&paths.data_dir) {
                // Adres olmasa da açık olana "kendini göster" de: penceresi bir şekilde gizlenmişse geri gelsin.
                // Öne getirme iznini de ver (Windows yalnızca öndeki sürecin pencere öne getirmesine izin verir).
                instance::allow_foreground();
                launch::send_to_existing(&pipe, &start_urls);
                std::thread::sleep(std::time::Duration::from_millis(300));
                instance::focus_existing();
                std::process::exit(0);
            }
            launch::serve(handle.clone(), pipe);
            if profile.is_none() {
                defaultbrowser::refresh_if_registered();
                #[cfg(windows)]
                shellicon::refresh_on_version_change(&paths.data_dir);
            }
            let (cfg, cfg_err) = config::load(&paths);
            std::fs::create_dir_all(&paths.data_dir)?;
            // Linux: çerezler, oturum ve geçmiş bu klasörlerde. Ev klasörü başkalarına açık olan dağıtımlarda da
            // yalnızca kullanıcı okuyabilsin (Windows'ta %LOCALAPPDATA% zaten kullanıcıya özel).
            #[cfg(unix)]
            for d in [&paths.data_dir, &paths.config_dir] {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700));
            }
            let db = store::open_store(&paths.data_dir, cfg.privacy.encrypt_data)?;
            db.prune_history(cfg.privacy.history_days);
            app.manage(db);

            net::init(handle.clone(), cfg.net_config(), paths.data_dir.clone());
            tools::load_rules(&paths.data_dir.join("header-rules.json"));
            ext::load(&paths.data_dir.join("extensions.json"));
            userscripts::load(&paths.scripts_dir());
            if !paths.plugins_dir().exists() {
                let _ = plugins::write_example(&paths.plugins_dir());
            }
            adblock::set_settings(cfg.privacy.adblock, cfg.privacy.adblock_allowlist.clone());
            if cfg.privacy.adblock {
                adblock::start(&handle, paths.adblock_dir(), cfg.privacy.adblock_lists.clone());
            }
            if let Some(e) = cfg_err {
                eprintln!("[kuzgun] config.toml okunamadı, varsayılanlar kullanılıyor: {e}");
            }
            keys::set_bindings(cfg.keybindings.iter());

            // İlk açılış büyütülmüş; sonra son bırakılan hâl (büyütülmüş ya da boyut + konum).
            let saved = windowstate::load(&paths.data_dir);
            let win = tauri::window::WindowBuilder::new(app, "main")
                .title("Kuzgun")
                .inner_size(1280.0, 820.0)
                .min_inner_size(560.0, 360.0)
                .decorations(false)
                // Linux'ta pencere efekti (Mica vb.) yok; saydam pencere bileşik masaüstü ister.
                .transparent(cfg!(windows))
                .visible(false)
                .build()?;
            // Kayıtlı yerleşimle göster (ilk açılışta büyütülmüş); büyütülmüşken de normal konum korunur.
            #[cfg(windows)]
            let state_handle = win.hwnd()?;
            #[cfg(not(windows))]
            let state_handle = &win;
            let maximized = windowstate::show(state_handle, saved);
            // Pencere Windows'un kendi işleviyle gösterildi; Tauri'ye de bildir. Yoksa Tauri pencereyi hâlâ gizli
            // sanır ve sonraki bir işlemde (ör. küçültülmüşken gelen bağlantıda geri açarken) gerçekten gizler:
            // süreç çalışır ama pencere ne ekranda ne görev çubuğunda olur.
            let _ = win.show();
            if maximized {
                let _ = win.maximize();
            }
            windowstate::update(&paths.data_dir, state_handle);
            let ws_dir = paths.data_dir.clone();
            apply_backdrop(&win, &cfg.appearance.backdrop);

            let size = win.inner_size()?.to_logical::<f64>(win.scale_factor()?);
            let mut shell = WebviewBuilder::new("shell", WebviewUrl::App("index.html".into()));
            if profile.is_some() {
                // Kabuğun kendi WebView2 verisi (localStorage vb.) de profil klasöründe dursun.
                shell = shell.data_directory(paths.data_dir.join("shell"));
            }
            let shell = shell.transparent(true).auto_resize().disable_drag_drop_handler().on_navigation(is_app_url);
            win.add_child(shell, LogicalPosition::new(0.0, 0.0), size)?;

            #[cfg(windows)]
            let (hwnd, host) = {
                let hwnd = win.hwnd()?;
                (hwnd, webview::create_host(hwnd)?)
            };
            #[cfg(not(windows))]
            let (hwnd, host) = (win.gtk_window()?, webview::create_host(&win)?);
            let watcher = start_watcher(&handle, &paths);
            app.manage(WatcherHolder(Mutex::new(watcher)));

            browser::install(browser::Browser::new(handle.clone(), paths, cfg, hwnd, host));
            browser::with(|b| {
                b.start();
                for u in start_urls {
                    b.create_tab(Some(u), None, true, false);
                }
            });

            let wh = handle.clone();
            let w2 = win.clone();
            let w3 = win.clone();
            win.on_window_event(move |e| match e {
                WindowEvent::Moved(_) => {
                    #[cfg(windows)]
                    if let Ok(h) = w3.hwnd() {
                        windowstate::update(&ws_dir, h);
                    }
                    #[cfg(not(windows))]
                    windowstate::update(&ws_dir, &w3);
                    browser::dispatch(&wh, |b| b.on_window_moved())
                }
                WindowEvent::Focused(true) => browser::dispatch(&wh, |b| b.on_window_focused()),
                WindowEvent::Resized(_) => {
                    #[cfg(windows)]
                    if let Ok(h) = w3.hwnd() {
                        windowstate::update(&ws_dir, h);
                    }
                    #[cfg(not(windows))]
                    windowstate::update(&ws_dir, &w3);
                    let min = w2.is_minimized().unwrap_or(false);
                    browser::dispatch(&wh, move |b| b.on_window_resized(min));
                }
                _ => {}
            });

            // Sekme uyutma + oturum kaydı zamanlayıcısı.
            let th = handle.clone();
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_secs(10));
                    browser::dispatch(&th, |b| b.tick());
                    windowstate::flush();
                    // Şifreli depo: değişiklik varsa diske yaz (ana iş parçacığını meşgul etmeden).
                    if let Err(e) = th.state::<store::Store>().persist_if_dirty() {
                        eprintln!("[kuzgun] veri kaydedilemedi: {e}");
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            term::term_open,
            term::term_write,
            term::term_resize,
            term::term_close,
            term::kali_status,
            term::kali_net_status,
            term::kali_enable_mirrored,
            term::tools_status,
            logfile::open_log_dir,
            defaultbrowser::default_browser_status,
            defaultbrowser::default_browser_make,
            updater::update_check,
            updater::update_install,
            commands::get_snapshot,
            commands::get_config,
            commands::config_set,
            commands::config_set_keybinding,
            commands::config_open_file,
            commands::open_data_dir,
            commands::read_user_theme,
            commands::list_user_themes,
            commands::apply_backdrop,
            commands::memory_stats,
            commands::tab_create,
            commands::tab_close,
            commands::tab_reopen,
            commands::tab_activate,
            commands::tab_navigate,
            commands::tab_back,
            commands::tab_forward,
            commands::tab_reload,
            commands::tab_stop,
            commands::tab_move,
            commands::tab_pin,
            commands::tab_mute,
            commands::tab_duplicate,
            commands::tab_devtools,
            commands::tab_zoom,
            commands::tab_suspend,
            commands::workspace_create,
            commands::workspace_update,
            commands::workspace_delete,
            commands::workspace_activate,
            commands::set_content_bounds,
            commands::focus_content,
            commands::focus_shell,
            commands::plugins_list,
            commands::plugin_code,
            commands::plugin_set_enabled,
            commands::plugins_open_dir,
            commands::scripts_list,
            commands::script_set_enabled,
            commands::script_create,
            commands::script_open,
            commands::extensions_list,
            commands::extension_add,
            commands::extension_remove,
            commands::extension_set_enabled,
            commands::cdp_call,
            commands::cdp_subscribe,
            commands::cdp_unsubscribe,
            commands::header_rules_get,
            commands::header_rules_set,
            commands::workspace_set_proxy,
            commands::repeater_send,
            commands::workspace_set_network,
            commands::workspace_set_ephemeral,
            commands::tor_new_identity,
            commands::net_status,
            commands::adblock_toggle_site,
            commands::adblock_update,
            commands::content_capture,
            commands::split_add,
            commands::split_remove,
            commands::split_clear,
            commands::split_layout,
            commands::content_set_frozen,
            commands::suggest,
            commands::history_list,
            commands::history_delete,
            commands::history_clear,
            commands::bookmark_list,
            commands::bookmark_add,
            commands::bookmark_remove,
            commands::bookmark_is,
            commands::brave_profiles,
            commands::import_brave,
        ])
        .build(tauri::generate_context!())
        .expect("Kuzgun başlatılamadı");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            windowstate::flush();
            browser::with(|b| b.shutdown());
            let _ = app.state::<store::Store>().persist_if_dirty();
        }
    });
}
