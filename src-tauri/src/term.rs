//! Gömülü terminal (Windows ConPTY ya da Linux pty) ve WSL/Kali durumu.
//!
//! Linux'ta "kali" terminali sistemin kendi kabuğudur (WSL gerekmez); "kali-root" sudo ile açılır.
//!
//! Yalnızca kabuk çağırabilir (web sayfaları IPC'ye erişemez). Çalıştırılabilecek programlar sabit bir listeden
//! seçilir: kabuktan keyfi bir komut satırı gelmez.

use base64::Engine;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde::Serialize;
use std::collections::HashMap;
use std::io::{Read, Write};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};
use tauri::{AppHandle, Emitter};

#[cfg_attr(not(windows), allow(dead_code))]
pub const KALI_DISTRO: &str = "kali-linux";
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Kullanıcının ev klasörü.
fn home() -> Option<std::ffi::OsString> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}

/// Linux: kullanıcının giriş kabuğu.
#[cfg(not(windows))]
fn login_shell() -> String {
    std::env::var("SHELL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/bin/bash".into())
}

#[cfg(not(windows))]
fn command_for(kind: &str) -> R<CommandBuilder> {
    let mut c = match kind {
        "kali" => {
            let mut c = CommandBuilder::new(login_shell());
            c.arg("-l");
            c
        }
        "kali-root" => {
            let mut c = CommandBuilder::new("sudo");
            c.arg("-i");
            c
        }
        other => return Err(format!("bilinmeyen terminal türü: {other}")),
    };
    if let Some(h) = home() {
        c.cwd(h);
    }
    c.env("TERM", "xterm-256color");
    c.env("COLORTERM", "truecolor");
    Ok(c)
}

struct Session {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
}

static SESSIONS: LazyLock<Mutex<HashMap<u32, Session>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT: AtomicU32 = AtomicU32::new(1);

type R<T> = Result<T, String>;

#[cfg(windows)]
fn command_for(kind: &str) -> R<CommandBuilder> {
    let mut c = match kind {
        "kali" => {
            let mut c = CommandBuilder::new("wsl.exe");
            c.args(["-d", KALI_DISTRO, "--cd", "~"]);
            c
        }
        "kali-root" => {
            let mut c = CommandBuilder::new("wsl.exe");
            c.args(["-d", KALI_DISTRO, "-u", "root", "--cd", "~"]);
            c
        }
        // Kurulum: indirir, kurar ve ilk açılışta kullanıcı adı/parola sorar (hepsi bu terminalde).
        "kali-install" => {
            let mut c = CommandBuilder::new("wsl.exe");
            c.args(["--install", "-d", KALI_DISTRO]);
            c
        }
        "powershell" => {
            let mut c = CommandBuilder::new("powershell.exe");
            c.arg("-NoLogo");
            c
        }
        "cmd" => CommandBuilder::new("cmd.exe"),
        other => return Err(format!("bilinmeyen terminal türü: {other}")),
    };
    if let Some(home) = home() {
        c.cwd(home);
    }
    c.env("TERM", "xterm-256color");
    c.env("COLORTERM", "truecolor");
    Ok(c)
}

/// Kali oturumunu Kuzgun'un alan ağından geçirmek için gerekenler.
struct Route {
    port: u16,
    mode: String,
    conf_wsl_path: String,
}

/// Windows yolunu WSL yoluna çevirir: C:\\Users\\x → /mnt/c/Users/x (Linux'ta yol olduğu gibi kalır).
#[cfg_attr(not(windows), allow(dead_code))]
fn to_wsl_path(p: &std::path::Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    match s.split_once(":/") {
        Some((drive, rest)) if drive.len() == 1 => format!("/mnt/{}/{rest}", drive.to_ascii_lowercase()),
        _ => s,
    }
}

fn proxychains_conf(port: u16) -> String {
    format!(
        "# Kuzgun tarafından oluşturuldu: Kali → Kuzgun alan ağı\nstrict_chain\nproxy_dns\nquiet_mode\n\
         tcp_read_time_out 15000\ntcp_connect_time_out 10000\nlocalnet 127.0.0.0/255.0.0.0\n\n[ProxyList]\nsocks5 127.0.0.1 {port}\n"
    )
}

fn route_for(app: &AppHandle, ws: String) -> R<Route> {
    let (port, mode, data_dir) = crate::browser::call(app, move |b| -> R<_> {
        let ports = b.ensure_net(&ws).map_err(|e| e.to_string())?;
        Ok((ports[0], format!("{:?}", b.mode_of(&ws)).to_lowercase(), b.paths.data_dir.clone()))
    })??;
    let dir = data_dir.join("kali");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let conf = dir.join(format!("proxychains-{port}.conf"));
    std::fs::write(&conf, proxychains_conf(port)).map_err(|e| e.to_string())?;
    let conf_path = if cfg!(windows) { to_wsl_path(&conf) } else { conf.to_string_lossy().into_owned() };
    Ok(Route { port, mode, conf_wsl_path: conf_path })
}

/// Kuzgun ağından geçen Kali kabuğu: proxy ortam değişkenleri + proxychains ayarı, sonra kullanıcının kendi kabuğu.
fn routed_kali(root: bool, r: &Route) -> CommandBuilder {
    #[cfg(windows)]
    let mut c = {
        let mut c = CommandBuilder::new("wsl.exe");
        c.args(["-d", KALI_DISTRO]);
        if root {
            c.args(["-u", "root"]);
        }
        c.args(["--cd", "~", "--exec", "env"]);
        c
    };
    #[cfg(not(windows))]
    let mut c = if root {
        let mut c = CommandBuilder::new("sudo");
        c.arg("env");
        c
    } else {
        CommandBuilder::new("env")
    };
    let http = format!("http://127.0.0.1:{}", r.port);
    let socks = format!("socks5h://127.0.0.1:{}", r.port);
    for (k, v) in [
        ("http_proxy", &http),
        ("https_proxy", &http),
        ("HTTP_PROXY", &http),
        ("HTTPS_PROXY", &http),
        ("ftp_proxy", &http),
        ("all_proxy", &socks),
        ("ALL_PROXY", &socks),
    ] {
        c.arg(format!("{k}={v}"));
    }
    c.arg("no_proxy=localhost,127.0.0.1,::1");
    c.arg("NO_PROXY=localhost,127.0.0.1,::1");
    c.arg(format!("PROXYCHAINS_CONF_FILE={}", r.conf_wsl_path));
    c.arg(format!("KUZGUN_NET={}", r.mode));
    c.args([
        "sh",
        "-c",
        "printf '\\033[38;5;141m[kuzgun] Bu terminal Kuzgun ağından çıkıyor (%s). HTTP/HTTPS araçları otomatik; \
         diğerleri için: proxychains4 <komut>. Ham paketler (nmap -sS, ping, UDP) proxy üzerinden geçemez.\\033[0m\\n' \"$KUZGUN_NET\"; \
         exec \"$(getent passwd \"$(id -un)\" | cut -d: -f7)\" -l",
    ]);
    c
}

#[derive(Serialize)]
pub struct Opened {
    pub id: u32,
    /// Kuzgun ağından geçiyorsa modun adı (tor, antidpi…).
    pub net: Option<String>,
}

#[tauri::command]
pub fn term_open(app: AppHandle, kind: String, cols: u16, rows: u16, workspace: Option<String>) -> R<Opened> {
    let routed = matches!(kind.as_str(), "kali" | "kali-root") && workspace.is_some();
    let (cmd, net) = if routed {
        let r = route_for(&app, workspace.unwrap())?;
        let mut c = routed_kali(kind == "kali-root", &r);
        if let Some(home) = home() {
            c.cwd(home);
        }
        c.env("TERM", "xterm-256color");
        c.env("COLORTERM", "truecolor");
        (c, Some(r.mode))
    } else {
        (command_for(&kind)?, None)
    };
    let pair = native_pty_system()
        .openpty(PtySize { rows: rows.max(2), cols: cols.max(10), pixel_width: 0, pixel_height: 0 })
        .map_err(|e| e.to_string())?;
    let child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    SESSIONS.lock().unwrap().insert(id, Session { master: pair.master, writer, child });

    std::thread::spawn(move || {
        let mut buf = vec![0u8; 32 * 1024];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let data = base64::engine::general_purpose::STANDARD.encode(&buf[..n]);
                    let _ = app.emit("term-data", serde_json::json!({ "id": id, "data": data }));
                }
            }
        }
        let code = SESSIONS.lock().unwrap().remove(&id).and_then(|mut s| s.child.wait().ok()).map(|st| st.exit_code());
        let _ = app.emit("term-exit", serde_json::json!({ "id": id, "code": code }));
    });
    Ok(Opened { id, net })
}

#[tauri::command]
pub fn term_write(id: u32, data: String) -> R<()> {
    let mut map = SESSIONS.lock().unwrap();
    let s = map.get_mut(&id).ok_or("terminal kapalı")?;
    s.writer.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
    s.writer.flush().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn term_resize(id: u32, cols: u16, rows: u16) -> R<()> {
    let map = SESSIONS.lock().unwrap();
    let s = map.get(&id).ok_or("terminal kapalı")?;
    s.master
        .resize(PtySize { rows: rows.max(2), cols: cols.max(10), pixel_width: 0, pixel_height: 0 })
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn term_close(id: u32) -> R<()> {
    if let Some(s) = SESSIONS.lock().unwrap().get_mut(&id) {
        let _ = s.child.kill();
    }
    Ok(())
}

/// Linux araç setinin denetlenen programları (terminal panelindeki araç menüsüyle aynı).
#[cfg_attr(windows, allow(dead_code))]
const LINUX_TOOLS: &[&str] = &[
    "nmap",
    "whois",
    "dig",
    "whatweb",
    "sslscan",
    "curl",
    "nikto",
    "gobuster",
    "ffuf",
    "sqlmap",
    "wafw00f",
    "hashid",
    "john",
    "hashcat",
    "hydra",
    "nc",
    "proxychains4",
];

/// PATH'te bu adda çalıştırılabilir dosya var mı?
#[cfg_attr(windows, allow(dead_code))]
fn in_path(name: &str, path: &std::ffi::OsStr) -> bool {
    std::env::split_paths(path).any(|d| d.join(name).is_file())
}

#[derive(Serialize)]
pub struct ToolsStatus {
    /// Kurulu olmayan araçlar (Windows'ta araçlar Kali'de olduğu için hep boş).
    pub missing: Vec<String>,
    /// Kurulum betiğinin yolu (yalnızca Linux).
    pub script: Option<String>,
}

/// Linux: eksik araçları bildirir ve araç kurulum betiğini veri klasörüne yazar.
#[tauri::command]
pub fn tools_status(app: AppHandle) -> R<ToolsStatus> {
    #[cfg(windows)]
    {
        let _ = app;
        Ok(ToolsStatus { missing: vec![], script: None })
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = std::env::var_os("PATH").unwrap_or_default();
        // sbin dizinleri normal kullanıcının PATH'inde olmayabilir.
        let path = {
            let mut p = path;
            p.push(":/usr/sbin:/sbin");
            p
        };
        let missing = LINUX_TOOLS.iter().filter(|t| !in_path(t, &path)).map(|t| t.to_string()).collect();
        let dir = crate::browser::call(&app, |b| b.paths.data_dir.join("tools"))?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let script = dir.join("install-tools.sh");
        std::fs::write(&script, include_str!("../linux/install-tools.sh")).map_err(|e| e.to_string())?;
        let _ = std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700));
        Ok(ToolsStatus { missing, script: Some(script.to_string_lossy().into_owned()) })
    }
}

#[derive(Serialize)]
pub struct KaliStatus {
    /// wsl.exe var ve çalışıyor.
    pub wsl: bool,
    /// Kali dağıtımı kurulu.
    pub installed: bool,
    pub distros: Vec<String>,
}

/// `wsl -l -q` çıktısı UTF-16LE gelir.
#[cfg_attr(not(windows), allow(dead_code))]
fn decode_wsl(bytes: &[u8]) -> String {
    if bytes.len() >= 2
        && bytes.len() % 2 == 0
        && bytes.iter().skip(1).step_by(2).filter(|b| **b == 0).count() * 2 >= bytes.len() / 2
    {
        let u: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&u)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_distros(bytes: &[u8]) -> Vec<String> {
    decode_wsl(bytes)
        .lines()
        .map(|l| l.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}' || c == '\0').to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// Linux: sistemin kendi kabuğu her zaman hazırdır.
#[cfg(not(windows))]
#[tauri::command]
pub async fn kali_status() -> R<KaliStatus> {
    Ok(KaliStatus { wsl: true, installed: true, distros: vec![] })
}

#[cfg(windows)]
#[tauri::command]
pub async fn kali_status() -> R<KaliStatus> {
    tauri::async_runtime::spawn_blocking(|| {
        let out = std::process::Command::new("wsl.exe").args(["-l", "-q"]).creation_flags(CREATE_NO_WINDOW).output();
        match out {
            Err(_) => KaliStatus { wsl: false, installed: false, distros: vec![] },
            Ok(o) => {
                // Dağıtım yokken wsl -l hata koduyla döner ama WSL'in kendisi kuruludur.
                let distros = if o.status.success() { parse_distros(&o.stdout) } else { vec![] };
                let installed = distros.iter().any(|d| d.eq_ignore_ascii_case(KALI_DISTRO));
                KaliStatus { wsl: true, installed, distros }
            }
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg_attr(not(windows), allow(dead_code))]
fn wslconfig_path() -> Option<std::path::PathBuf> {
    std::env::var_os("USERPROFILE").map(|h| std::path::PathBuf::from(h).join(".wslconfig"))
}

/// .wslconfig içinde [wsl2] networkingMode=mirrored var mı?
#[cfg_attr(not(windows), allow(dead_code))]
pub fn is_mirrored(text: &str) -> bool {
    let mut in_wsl2 = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_wsl2 = line.eq_ignore_ascii_case("[wsl2]");
        } else if in_wsl2 {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim().eq_ignore_ascii_case("networkingMode") {
                    return v.trim().trim_matches('"').eq_ignore_ascii_case("mirrored");
                }
            }
        }
    }
    false
}

/// Diğer ayarlara dokunmadan networkingMode=mirrored yapar.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn with_mirrored(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut in_wsl2 = false;
    let mut has_section = false;
    let mut done = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            if in_wsl2 && !done {
                out.push("networkingMode=mirrored".into());
                done = true;
            }
            in_wsl2 = t.eq_ignore_ascii_case("[wsl2]");
            has_section |= in_wsl2;
        } else if in_wsl2 && t.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("networkingMode")) {
            if !done {
                out.push("networkingMode=mirrored".into());
                done = true;
            }
            continue;
        }
        out.push(line.to_string());
    }
    if in_wsl2 && !done {
        out.push("networkingMode=mirrored".into());
        done = true;
    }
    if !has_section && !done {
        if out.last().is_some_and(|l| !l.trim().is_empty()) {
            out.push(String::new());
        }
        out.push("[wsl2]".into());
        out.push("networkingMode=mirrored".into());
    }
    out.join("\r\n") + "\r\n"
}

/// Linux: kabuk Kuzgun'la aynı makinede; 127.0.0.1 doğrudan erişilir, ayar gerekmez.
#[cfg(not(windows))]
#[tauri::command]
pub fn kali_net_status() -> bool {
    true
}

#[cfg(not(windows))]
#[tauri::command]
pub async fn kali_enable_mirrored() -> R<()> {
    Ok(())
}

#[cfg(windows)]
#[tauri::command]
pub fn kali_net_status() -> bool {
    wslconfig_path().and_then(|p| std::fs::read_to_string(p).ok()).is_some_and(|t| is_mirrored(&t))
}

/// Kullanıcı onayıyla: .wslconfig'i yedekler, mirrored yapar ve WSL'i yeniden başlatır (açık Kali oturumları kapanır).
#[cfg(windows)]
#[tauri::command]
pub async fn kali_enable_mirrored() -> R<()> {
    tauri::async_runtime::spawn_blocking(|| -> R<()> {
        let path = wslconfig_path().ok_or("kullanıcı klasörü bulunamadı")?;
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        if !old.is_empty() {
            std::fs::write(path.with_extension("wslconfig.kuzgun-yedek"), &old).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, with_mirrored(&old)).map_err(|e| e.to_string())?;
        let _ = std::process::Command::new("wsl.exe").arg("--shutdown").creation_flags(CREATE_NO_WINDOW).status();
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_utf16_distro_list() {
        let text = "Ubuntu\r\nkali-linux\r\n";
        let bytes: Vec<u8> = text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        assert_eq!(parse_distros(&bytes), vec!["Ubuntu", "kali-linux"]);
    }

    #[cfg(windows)]
    #[test]
    fn conpty_runs_cmd_and_returns_output() {
        let pair =
            native_pty_system().openpty(PtySize { rows: 24, cols: 80, pixel_width: 0, pixel_height: 0 }).unwrap();
        let mut c = CommandBuilder::new("cmd.exe");
        c.args(["/c", "echo kuzgun-pty-ok"]);
        let mut child = pair.slave.spawn_command(c).unwrap();
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().unwrap();
        // ConPTY açılışta imleç konumu sorar (ESC[6n); xterm.js bunu kendisi yanıtlar, testte biz yanıtlıyoruz.
        let mut writer = pair.master.take_writer().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut out = Vec::new();
            let mut buf = [0u8; 4096];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                out.extend_from_slice(&buf[..n]);
                if buf[..n].windows(4).any(|w| w == b"[6n") {
                    let _ = writer.write_all(b"[1;1R");
                }
                if String::from_utf8_lossy(&out).contains("kuzgun-pty-ok") {
                    break;
                }
            }
            let _ = tx.send(out);
        });
        let out = rx.recv_timeout(std::time::Duration::from_secs(10)).expect("çıktı gelmedi");
        eprintln!("{:?}", String::from_utf8_lossy(&out));
        let _ = child.wait();
        assert!(String::from_utf8_lossy(&out).contains("kuzgun-pty-ok"));
    }

    #[test]
    fn wslconfig_mirrored_edit_keeps_other_settings() {
        assert!(!is_mirrored(""));
        let a = with_mirrored("");
        assert!(is_mirrored(&a) && a.contains("[wsl2]"));
        let b = with_mirrored("[wsl2]\nmemory=8GB\nnetworkingMode=nat\n[experimental]\nsparseVhd=true\n");
        assert!(is_mirrored(&b));
        assert!(b.contains("memory=8GB") && b.contains("sparseVhd=true") && !b.contains("=nat"));
        let c = with_mirrored("[experimental]\nautoMemoryReclaim=gradual\n");
        assert!(is_mirrored(&c) && c.contains("autoMemoryReclaim=gradual"));
        let d = with_mirrored("[wsl2]\nswap=0\n");
        assert!(is_mirrored(&d) && d.contains("swap=0"));
        assert_eq!(with_mirrored(&d), d, "ikinci kez çalıştırmak değiştirmemeli");
    }

    #[test]
    fn wsl_paths_and_proxychains_conf() {
        assert_eq!(
            to_wsl_path(std::path::Path::new(r"C:\Users\k\data\kali\p.conf")),
            "/mnt/c/Users/k/data/kali/p.conf"
        );
        let c = proxychains_conf(41234);
        assert!(c.contains("socks5 127.0.0.1 41234") && c.contains("proxy_dns") && c.contains("strict_chain"));
    }

    #[test]
    fn finds_programs_in_path() {
        let dir = std::env::temp_dir().join(format!("kuzgun-path-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("nmap"), "").unwrap();
        let path = std::env::join_paths([dir.clone()]).unwrap();
        assert!(in_path("nmap", &path));
        assert!(!in_path("sqlmap", &path));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_unknown_kind() {
        assert!(command_for("bash -c 'rm -rf /'").is_err());
        assert!(command_for("kali").is_ok());
        #[cfg(not(windows))]
        assert!(command_for("powershell").is_err(), "Linux'ta Windows kabukları yok");
    }
}
