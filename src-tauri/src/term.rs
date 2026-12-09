//! Gömülü terminal (Windows ConPTY) ve WSL/Kali durumu.
//!
//! Yalnızca kabuk çağırabilir (web sayfaları IPC'ye erişemez). Çalıştırılabilecek programlar sabit bir listeden
//! seçilir: kabuktan keyfi bir komut satırı gelmez.

use base64::Engine;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde::Serialize;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};
use tauri::{AppHandle, Emitter};

pub const KALI_DISTRO: &str = "kali-linux";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct Session {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
}

static SESSIONS: LazyLock<Mutex<HashMap<u32, Session>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT: AtomicU32 = AtomicU32::new(1);

type R<T> = Result<T, String>;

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
    if let Some(home) = std::env::var_os("USERPROFILE") {
        c.cwd(home);
    }
    c.env("TERM", "xterm-256color");
    c.env("COLORTERM", "truecolor");
    Ok(c)
}

#[tauri::command]
pub fn term_open(app: AppHandle, kind: String, cols: u16, rows: u16) -> R<u32> {
    let cmd = command_for(&kind)?;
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
    Ok(id)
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

#[derive(Serialize)]
pub struct KaliStatus {
    /// wsl.exe var ve çalışıyor.
    pub wsl: bool,
    /// Kali dağıtımı kurulu.
    pub installed: bool,
    pub distros: Vec<String>,
}

/// `wsl -l -q` çıktısı UTF-16LE gelir.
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

pub fn parse_distros(bytes: &[u8]) -> Vec<String> {
    decode_wsl(bytes)
        .lines()
        .map(|l| l.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}' || c == '\0').to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_utf16_distro_list() {
        let text = "Ubuntu\r\nkali-linux\r\n";
        let bytes: Vec<u8> = text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        assert_eq!(parse_distros(&bytes), vec!["Ubuntu", "kali-linux"]);
    }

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
    fn rejects_unknown_kind() {
        assert!(command_for("bash -c 'rm -rf /'").is_err());
        assert!(command_for("kali").is_ok());
    }
}
