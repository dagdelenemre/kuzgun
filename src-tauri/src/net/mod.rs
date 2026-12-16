//! Yerel ağ yönlendiricisi.
//!
//! Her çalışma alanının WebView2 ortamı `--proxy-server=socks5://127.0.0.1:<port>` ile başlar; tüm trafiği
//! (DNS dahil: SOCKS5'te alan adı çözümü proxy'de yapılır) buradaki dinleyiciye gelir. Bağlantının nereye
//! gideceğine alanın o anki modu karar verir:
//!
//!   direct    → doğrudan (DNS, DoH ile)
//!   antidpi   → doğrudan + ilk paket bölünerek (bkz. antidpi.rs)
//!   tor       → Arti üzerinden Tor ağı
//!   wireguard → kullanıcının WireGuard sunucusu (kullanıcı alanında, sistem VPN'i gerekmez)
//!   proxy     → harici proxy (Burp/ZAP gibi: http:// veya socks5://)
//!
//! Mod değişince o alanın açık bağlantıları kesilir: tarayıcı yeniden bağlanır ve yeni moda geçer.
//! Seçili yol kullanılamıyorsa bağlantı BAŞARISIZ olur; asla sessizce doğrudan bağlantıya düşülmez.

pub mod antidpi;
pub mod dns;
pub mod tor;
pub mod wg;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::Duration;
use tauri::AppHandle;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::watch;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Direct,
    Antidpi,
    Tor,
    Wireguard,
    Proxy,
}

impl Mode {
    pub fn parse(s: &str) -> Mode {
        match s {
            "antidpi" => Mode::Antidpi,
            "tor" => Mode::Tor,
            "wireguard" => Mode::Wireguard,
            "proxy" => Mode::Proxy,
            _ => Mode::Direct,
        }
    }
}

#[derive(Debug, Clone)]
pub struct NetConfig {
    pub doh: bool,
    pub doh_servers: Vec<String>,
    pub antidpi: antidpi::Method,
    pub upstream_proxy: String,
    pub wireguard_config: String,
}

/// Alan başına dinleyici sayısı. Chromium tek bir proxy sunucusuna en fazla 32 eşzamanlı bağlantı açar;
/// birden fazla port + PAC ile alan adları portlara dağıtılır ve bu sınır pratikte kalkar.
pub const PORTS_PER_WORKSPACE: usize = 4;

struct WsEntry {
    ports: Vec<u16>,
    mode: Mode,
    generation: watch::Sender<u64>,
    /// Bu alana özel harici proxy (boşsa config'teki upstream_proxy).
    upstream: Option<String>,
    /// "proxy" modunda proxy'nin (Burp/ZAP) kendi TLS sertifikasını kabul et.
    trust_cert: bool,
}

pub struct Net {
    app: AppHandle,
    /// Alan başına son hata bildirimi zamanı (bildirim yağmuru olmasın).
    last_error: Mutex<HashMap<String, std::time::Instant>>,
    cfg: RwLock<NetConfig>,
    ws: Mutex<HashMap<String, WsEntry>>,
    pub doh: dns::Doh,
    pub tor: Arc<tor::Tor>,
    pub wg: Arc<wg::Wg>,
}

static NET: OnceLock<Arc<Net>> = OnceLock::new();

pub fn get() -> &'static Arc<Net> {
    NET.get().expect("ağ katmanı başlatılmadı")
}

pub fn init(app: AppHandle, cfg: NetConfig, data_dir: PathBuf) -> Arc<Net> {
    let net = Arc::new(Net {
        doh: dns::Doh::new(cfg.doh_servers.clone()),
        tor: Arc::new(tor::Tor::new(app.clone(), data_dir.join("tor"))),
        wg: Arc::new(wg::Wg::new(app.clone())),
        app,
        last_error: Mutex::new(HashMap::new()),
        cfg: RwLock::new(cfg),
        ws: Mutex::new(HashMap::new()),
    });
    let _ = NET.set(net.clone());
    net
}

trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

impl Net {
    pub fn set_config(&self, cfg: NetConfig) {
        self.doh.set_servers(cfg.doh_servers.clone());
        let wg_changed = self.cfg.read().unwrap().wireguard_config != cfg.wireguard_config;
        *self.cfg.write().unwrap() = cfg;
        if wg_changed {
            self.wg.stop();
            if self.ws.lock().unwrap().values().any(|e| e.mode == Mode::Wireguard) {
                self.start_wireguard();
            }
        }
    }

    /// Alan için dinleyicileri açar (yoksa) ve portlarını döndürür. Ana iş parçacığından çağrılabilir.
    pub fn ensure_listener(self: &Arc<Self>, ws: &str, mode: Mode) -> std::io::Result<Vec<u16>> {
        if let Some(e) = self.ws.lock().unwrap().get(ws) {
            return Ok(e.ports.clone());
        }
        let mut listeners = Vec::with_capacity(PORTS_PER_WORKSPACE);
        for _ in 0..PORTS_PER_WORKSPACE {
            let l = std::net::TcpListener::bind(("127.0.0.1", 0))?;
            l.set_nonblocking(true)?;
            listeners.push(l);
        }
        let ports: Vec<u16> = listeners.iter().filter_map(|l| l.local_addr().ok().map(|a| a.port())).collect();
        let (tx, _) = watch::channel(0u64);
        self.ws.lock().unwrap().insert(
            ws.to_string(),
            WsEntry { ports: ports.clone(), mode, generation: tx, upstream: None, trust_cert: false },
        );
        self.on_mode_selected(mode);
        for l in listeners {
            self.accept_loop(ws, l);
        }
        Ok(ports)
    }

    fn accept_loop(self: &Arc<Self>, ws: &str, std_listener: std::net::TcpListener) {
        let me = self.clone();
        let ws = ws.to_string();
        tauri::async_runtime::spawn(async move {
            let listener = match tokio::net::TcpListener::from_std(std_listener) {
                Ok(l) => l,
                Err(e) => return eprintln!("[kuzgun] dinleyici açılamadı: {e}"),
            };
            loop {
                match listener.accept().await {
                    Ok((stream, peer)) => {
                        // Yalnızca bu makineden gelen bağlantılar (bind zaten 127.0.0.1).
                        if !peer.ip().is_loopback() {
                            continue;
                        }
                        let me = me.clone();
                        let ws = ws.clone();
                        tokio::spawn(async move {
                            let _ = me.handle(&ws, stream).await;
                        });
                    }
                    Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
                }
            }
        });
    }

    /// Seçilen yol çalışmıyorsa kabuğa bildir (alan başına en fazla 6 sn'de bir).
    /// Doğrudan/Anti-DPI'da tek tek sitelerin hataları normaldir; yalnızca yolun kendisi bozuksa bildirilir.
    fn report_error(&self, ws: &str, mode: Mode, err: &str) {
        use tauri::Emitter;
        if matches!(mode, Mode::Direct | Mode::Antidpi) {
            return;
        }
        {
            let mut last = self.last_error.lock().unwrap();
            let now = std::time::Instant::now();
            if last.get(ws).is_some_and(|t| now.duration_since(*t) < Duration::from_secs(6)) {
                return;
            }
            last.insert(ws.to_string(), now);
        }
        let target = match mode {
            Mode::Proxy => self
                .ws
                .lock()
                .unwrap()
                .get(ws)
                .and_then(|e| e.upstream.clone())
                .unwrap_or_else(|| self.cfg.read().unwrap().upstream_proxy.clone()),
            _ => String::new(),
        };
        let _ = self
            .app
            .emit("net-error", serde_json::json!({ "workspace": ws, "mode": mode, "target": target, "message": err }));
    }

    /// Alana özel proxy adresi ve sertifika güveni. Proxy modundaysa bağlantılar yenilenir.
    pub fn set_proxy(&self, ws: &str, upstream: Option<String>, trust_cert: bool) {
        if let Some(e) = self.ws.lock().unwrap().get_mut(ws) {
            let changed = e.upstream != upstream || e.trust_cert != trust_cert;
            e.upstream = upstream.filter(|u| !u.trim().is_empty());
            e.trust_cert = trust_cert;
            if changed && e.mode == Mode::Proxy {
                e.generation.send_modify(|g| *g += 1);
            }
        }
    }

    /// Sertifika hatası kabul edilebilir mi? Yalnızca proxy modunda ve kullanıcı izin verdiyse.
    pub fn allows_cert_errors(&self, ws: &str) -> bool {
        self.ws.lock().unwrap().get(ws).map(|e| e.mode == Mode::Proxy && e.trust_cert).unwrap_or(false)
    }

    /// Modu değiştirir ve alanın açık bağlantılarını keser.
    pub fn set_mode(&self, ws: &str, mode: Mode) {
        if let Some(e) = self.ws.lock().unwrap().get_mut(ws) {
            e.mode = mode;
            e.generation.send_modify(|g| *g += 1);
        }
        self.on_mode_selected(mode);
    }

    /// Alanın tüm bağlantılarını keser (yeni Tor kimliği vb. için).
    pub fn reset_connections(&self, ws: &str) {
        if let Some(e) = self.ws.lock().unwrap().get(ws) {
            e.generation.send_modify(|g| *g += 1);
        }
    }

    pub fn new_tor_identity(&self, ws: &str) {
        self.tor.new_identity(ws);
        self.reset_connections(ws);
    }

    pub fn forget(&self, ws: &str) {
        self.reset_connections(ws);
        self.ws.lock().unwrap().remove(ws);
    }

    fn on_mode_selected(&self, mode: Mode) {
        match mode {
            Mode::Tor => self.tor.warm_up(),
            Mode::Wireguard => self.start_wireguard(),
            _ => {}
        }
    }

    fn start_wireguard(&self) {
        let path = self.cfg.read().unwrap().wireguard_config.clone();
        self.wg.start(&path);
    }

    // ───────────────────────── SOCKS5 ─────────────────────────

    async fn handle(self: Arc<Self>, ws: &str, mut client: TcpStream) -> std::io::Result<()> {
        client.set_nodelay(true)?;
        // Aynı port hem SOCKS5 (tarayıcı sekmeleri) hem HTTP proxy (Kali'deki araçlar: wget, apt, Python, Go) konuşur.
        let (host, port, front) = match tokio::time::timeout(Duration::from_secs(10), accept_request(&mut client)).await
        {
            Ok(Ok(t)) => t,
            _ => return Ok(()),
        };
        let (mode, mut gen_rx) = {
            let map = self.ws.lock().unwrap();
            let Some(e) = map.get(ws) else { return Ok(()) };
            (e.mode, e.generation.subscribe())
        };
        let start_gen = *gen_rx.borrow_and_update();

        let upstream: Result<Box<dyn Io>, String> = match mode {
            Mode::Direct | Mode::Antidpi => self.connect_direct(&host, port).await.map(|s| Box::new(s) as Box<dyn Io>),
            Mode::Tor => self.tor.connect(ws, &host, port).await.map(|s| Box::new(s) as Box<dyn Io>),
            Mode::Wireguard => self.wg.connect(&host, port).await.map(|s| Box::new(s) as Box<dyn Io>),
            Mode::Proxy => self.connect_upstream_proxy(ws, &host, port).await.map(|s| Box::new(s) as Box<dyn Io>),
        };
        let mut upstream = match upstream {
            Ok(u) => u,
            Err(e) => {
                // Günlüğe site adı yazılmaz (gizlilik): hata metninden de çıkarılır.
                eprintln!(
                    "[kuzgun] {mode:?} bağlantısı başarısız (port {port}): {}",
                    e.replace(host.as_str(), "<site>")
                );
                self.report_error(ws, mode, &e);
                let _ = match &front {
                    // 0x04: ana makineye ulaşılamıyor
                    Front::Socks => client.write_all(&[5, 4, 0, 1, 0, 0, 0, 0, 0, 0]).await,
                    _ => {
                        let body = format!("Kuzgun: {mode:?} yolu basarisiz ({host}:{port}): {e}\n");
                        let head = format!(
                            "HTTP/1.1 502 Bad Gateway\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        client.write_all([head.as_bytes(), body.as_bytes()].concat().as_slice()).await
                    }
                };
                return Ok(());
            }
        };
        // Bu arada mod değiştiyse bu bağlantıyı kullanma.
        if *gen_rx.borrow() != start_gen {
            return Ok(());
        }
        match &front {
            Front::Socks => client.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?,
            Front::HttpConnect => client.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n").await?,
            Front::HttpPlain(head) => {
                // Düz HTTP isteği: başlık zaten okundu, hedefe biz iletiyoruz (Anti-DPI yalnızca TLS içindir).
                upstream.write_all(head).await?;
                tokio::select! {
                    _ = tokio::io::copy_bidirectional(&mut client, &mut upstream) => {}
                    _ = gen_rx.changed() => {}
                }
                return Ok(());
            }
        }

        if mode == Mode::Antidpi {
            let method = self.cfg.read().unwrap().antidpi;
            antidpi::send_first_flight(&mut client, &mut upstream, method).await?;
        }

        tokio::select! {
            _ = tokio::io::copy_bidirectional(&mut client, &mut upstream) => {}
            _ = gen_rx.changed() => {}
        }
        Ok(())
    }

    async fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, String> {
        let use_doh = self.cfg.read().unwrap().doh;
        if use_doh {
            self.doh.resolve(host).await
        } else {
            tokio::net::lookup_host((host, 0)).await.map(|it| it.map(|a| a.ip()).collect()).map_err(|e| e.to_string())
        }
    }

    async fn connect_direct(&self, host: &str, port: u16) -> Result<TcpStream, String> {
        let ips = self.resolve(host).await?;
        let mut last = format!("{host}: adres yok");
        for ip in ips {
            match tokio::time::timeout(Duration::from_secs(8), TcpStream::connect(SocketAddr::new(ip, port))).await {
                Ok(Ok(s)) => {
                    let _ = s.set_nodelay(true);
                    return Ok(s);
                }
                Ok(Err(e)) => last = e.to_string(),
                Err(_) => last = "zaman aşımı".into(),
            }
        }
        Err(last)
    }

    async fn connect_upstream_proxy(&self, ws: &str, host: &str, port: u16) -> Result<TcpStream, String> {
        let own = self.ws.lock().unwrap().get(ws).and_then(|e| e.upstream.clone());
        let url = own.unwrap_or_else(|| self.cfg.read().unwrap().upstream_proxy.clone());
        let (scheme, addr) = url.split_once("://").unwrap_or(("http", url.as_str()));
        let addr = addr.trim_end_matches('/');
        let mut s = TcpStream::connect(addr).await.map_err(|e| format!("proxy {addr}: {e}"))?;
        let _ = s.set_nodelay(true);
        match scheme {
            "socks5" | "socks5h" => {
                s.write_all(&[5, 1, 0]).await.map_err(|e| e.to_string())?;
                let mut r = [0u8; 2];
                s.read_exact(&mut r).await.map_err(|e| e.to_string())?;
                if r != [5, 0] {
                    return Err("SOCKS5 proxy kimlik doğrulaması istiyor".into());
                }
                let mut req = vec![5, 1, 0, 3, host.len() as u8];
                req.extend_from_slice(host.as_bytes());
                req.extend_from_slice(&port.to_be_bytes());
                s.write_all(&req).await.map_err(|e| e.to_string())?;
                read_socks5_reply(&mut s).await?;
            }
            _ => {
                let target = if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") };
                let req = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n");
                s.write_all(req.as_bytes()).await.map_err(|e| e.to_string())?;
                let mut buf = Vec::with_capacity(256);
                let mut byte = [0u8; 1];
                while !buf.ends_with(b"\r\n\r\n") {
                    if s.read(&mut byte).await.map_err(|e| e.to_string())? == 0 || buf.len() > 8192 {
                        return Err("proxy yanıtı yarım kaldı".into());
                    }
                    buf.push(byte[0]);
                }
                let line = String::from_utf8_lossy(&buf);
                if !line.split_whitespace().nth(1).is_some_and(|c| c == "200") {
                    return Err(format!("proxy reddetti: {}", line.lines().next().unwrap_or("")));
                }
            }
        }
        Ok(s)
    }
}

/// SOCKS5 sunucu el sıkışması. Yalnızca kimlik doğrulamasız CONNECT desteklenir
/// (UDP ASSOCIATE yok: WebRTC'nin proxy dışı UDP'si böylece tamamen kapanır).
/// İstemcinin konuştuğu proxy protokolü.
enum Front {
    Socks,
    /// HTTP CONNECT (HTTPS ve diğer TCP tünelleri).
    HttpConnect,
    /// Mutlak adresli düz HTTP isteği; hedefe gönderilecek, yeniden yazılmış başlık.
    HttpPlain(Vec<u8>),
}

async fn accept_request(s: &mut TcpStream) -> std::io::Result<(String, u16, Front)> {
    let mut first = [0u8; 1];
    if s.peek(&mut first).await? == 0 {
        return Err(std::io::Error::other("bağlantı kapandı"));
    }
    if first[0] == 5 {
        let (h, p) = socks5_handshake(s).await?;
        return Ok((h, p, Front::Socks));
    }
    // HTTP başlığını oku (en fazla 32 KB).
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 2048];
    let end = loop {
        let n = s.read(&mut chunk).await?;
        if n == 0 {
            return Err(std::io::Error::other("başlık tamamlanmadı"));
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        if buf.len() > 32 * 1024 {
            return Err(std::io::Error::other("başlık çok uzun"));
        }
    };
    match parse_http_proxy_request(&buf[..end]) {
        Ok((host, port, None)) => Ok((host, port, Front::HttpConnect)),
        Ok((host, port, Some(mut head))) => {
            head.extend_from_slice(&buf[end..]); // başlıkla birlikte gelen gövde baytları
            Ok((host, port, Front::HttpPlain(head)))
        }
        Err(e) => {
            let _ = s.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\nContent-Length: 0\r\n\r\n").await;
            Err(std::io::Error::other(e))
        }
    }
}

fn split_host_port(hp: &str, default_port: u16) -> Option<(String, u16)> {
    if let Some(rest) = hp.strip_prefix('[') {
        let (h, after) = rest.split_once(']')?;
        let port = match after.strip_prefix(':') {
            Some(p) => p.parse().ok()?,
            None if after.is_empty() => default_port,
            None => return None,
        };
        return Some((h.to_string(), port));
    }
    match hp.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => Some((h.to_string(), p.parse().ok()?)),
        Some(_) => None,
        None => Some((hp.to_string(), default_port)),
    }
}

/// HTTP proxy isteğini çözer. CONNECT için başlık None; düz istek için hedefe gidecek başlık
/// (istek satırı göreli adrese çevrilir, Proxy-* başlıkları atılır, bağlantı tek istekle sınırlanır).
fn parse_http_proxy_request(head: &[u8]) -> Result<(String, u16, Option<Vec<u8>>), String> {
    let text = std::str::from_utf8(head).map_err(|_| "başlık UTF-8 değil")?;
    let mut lines = text.split("\r\n");
    let request = lines.next().ok_or("boş istek")?;
    let mut parts = request.split(' ');
    let (method, target, version) = match (parts.next(), parts.next(), parts.next()) {
        (Some(m), Some(t), Some(v)) if v.starts_with("HTTP/") => (m, t, v),
        _ => return Err("geçersiz istek satırı".into()),
    };
    if method.eq_ignore_ascii_case("CONNECT") {
        let (h, p) = split_host_port(target, 443).ok_or("geçersiz CONNECT hedefi")?;
        return Ok((h, p, None));
    }
    let rest = target.strip_prefix("http://").ok_or("yalnızca http:// mutlak adresler (HTTPS için CONNECT)")?;
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let authority = authority.rsplit_once('@').map(|(_, a)| a).unwrap_or(authority);
    let (host, port) = split_host_port(authority, 80).ok_or("geçersiz adres")?;
    let mut out = format!("{method} {path} {version}\r\n");
    for line in lines.filter(|l| !l.is_empty()) {
        let name = line.split(':').next().unwrap_or("").trim().to_ascii_lowercase();
        if name.starts_with("proxy-") || name == "connection" || name == "keep-alive" {
            continue;
        }
        out.push_str(line);
        out.push_str("\r\n");
    }
    out.push_str("Connection: close\r\n\r\n");
    Ok((host, port, Some(out.into_bytes())))
}

async fn socks5_handshake(s: &mut TcpStream) -> std::io::Result<(String, u16)> {
    let mut hdr = [0u8; 2];
    s.read_exact(&mut hdr).await?;
    if hdr[0] != 5 {
        return Err(std::io::Error::other("SOCKS5 değil"));
    }
    let mut methods = vec![0u8; hdr[1] as usize];
    s.read_exact(&mut methods).await?;
    s.write_all(&[5, 0]).await?;

    let mut req = [0u8; 4];
    s.read_exact(&mut req).await?;
    if req[1] != 1 {
        s.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]).await?; // komut desteklenmiyor
        return Err(std::io::Error::other("yalnızca CONNECT"));
    }
    let host = match req[3] {
        1 => {
            let mut a = [0u8; 4];
            s.read_exact(&mut a).await?;
            IpAddr::from(a).to_string()
        }
        4 => {
            let mut a = [0u8; 16];
            s.read_exact(&mut a).await?;
            IpAddr::from(a).to_string()
        }
        3 => {
            let mut len = [0u8; 1];
            s.read_exact(&mut len).await?;
            let mut name = vec![0u8; len[0] as usize];
            s.read_exact(&mut name).await?;
            String::from_utf8_lossy(&name).into_owned()
        }
        _ => return Err(std::io::Error::other("bilinmeyen adres tipi")),
    };
    let mut port = [0u8; 2];
    s.read_exact(&mut port).await?;
    Ok((host, u16::from_be_bytes(port)))
}

async fn read_socks5_reply(s: &mut TcpStream) -> Result<(), String> {
    let mut r = [0u8; 4];
    s.read_exact(&mut r).await.map_err(|e| e.to_string())?;
    if r[1] != 0 {
        return Err(format!("SOCKS5 proxy hata kodu {}", r[1]));
    }
    let skip = match r[3] {
        1 => 4,
        4 => 16,
        3 => {
            let mut l = [0u8; 1];
            s.read_exact(&mut l).await.map_err(|e| e.to_string())?;
            l[0] as usize
        }
        _ => 0,
    };
    let mut rest = vec![0u8; skip + 2];
    s.read_exact(&mut rest).await.map_err(|e| e.to_string())?;
    Ok(())
}

/// Alan adlarını portlara dağıtan PAC betiği. Yalnızca localhost doğrudan gider; geri düşme (DIRECT) yoktur.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn pac_script(ports: &[u16]) -> String {
    let list = ports.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(",");
    format!(
        "function FindProxyForURL(url, host) {{
         if (host == \"localhost\" || host == \"[::1]\" || shExpMatch(host, \"127.*\")) return \"DIRECT\";
         var p = [{list}], h = 0;
         for (var i = 0; i < host.length; i++) h = (h * 31 + host.charCodeAt(i)) | 0;
         return \"SOCKS5 127.0.0.1:\" + p[(h >>> 0) % p.length];
}}"
    )
}

/// Hızlı doğrudan mod: Chromium'un kendi ağ yığını (QUIC, kendi DNS önbelleği, bağlantı sınırı yok).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn native_args(block_webrtc_leak: bool) -> String {
    if block_webrtc_leak {
        // Proxy yokken yerel ağ adresleri sızmasın; genel IP doğrudan modda zaten görünür.
        " --force-webrtc-ip-handling-policy=default_public_interface_only".to_string()
    } else {
        String::new()
    }
}

/// WebView2 ortamına eklenecek Chromium argümanları (proxy'li modlar).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn browser_args(ports: &[u16], block_webrtc_leak: bool) -> String {
    use base64::Engine;
    let proxy = if ports.len() == 1 {
        format!(" --proxy-server=socks5://127.0.0.1:{}", ports[0])
    } else {
        let pac = base64::engine::general_purpose::STANDARD.encode(pac_script(ports));
        format!(" --proxy-pac-url=\"data:application/x-ns-proxy-autoconfig;base64,{pac}\"")
    };
    // Yerel DNS tamamen kapalı: tüm adlar proxy'de (DoH / Tor / tünel) çözülür.
    let mut a = [
        proxy,
        // Proxy'nin kendi adresi (127.0.0.1) ve yerel geliştirme sunucuları (localhost) hariç tutulmalı.
        r#" --host-resolver-rules="MAP * ~NOTFOUND , EXCLUDE 127.0.0.1 , EXCLUDE localhost""#.to_string(),
        " --disable-quic".to_string(),
    ]
    .concat();
    if block_webrtc_leak {
        a.push_str(" --force-webrtc-ip-handling-policy=disable_non_proxied_udp");
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn socks5_domain_request_is_parsed() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let client = tokio::spawn(async move {
            let mut c = TcpStream::connect(addr).await.unwrap();
            c.write_all(&[5, 1, 0]).await.unwrap();
            let mut r = [0u8; 2];
            c.read_exact(&mut r).await.unwrap();
            assert_eq!(r, [5, 0]);
            let mut req = vec![5, 1, 0, 3, 11];
            req.extend_from_slice(b"example.com");
            req.extend_from_slice(&443u16.to_be_bytes());
            c.write_all(&req).await.unwrap();
        });
        let (mut s, _) = listener.accept().await.unwrap();
        let (host, port) = socks5_handshake(&mut s).await.unwrap();
        client.await.unwrap();
        assert_eq!((host.as_str(), port), ("example.com", 443));
    }

    #[test]
    fn http_proxy_requests_are_parsed() {
        let (h, p, head) = parse_http_proxy_request(b"CONNECT example.com:8443 HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert_eq!((h.as_str(), p, head.is_none()), ("example.com", 8443, true));
        let (h, p, _) = parse_http_proxy_request(b"CONNECT [2001:db8::1]:443 HTTP/1.1\r\n\r\n").unwrap();
        assert_eq!((h.as_str(), p), ("2001:db8::1", 443));

        let req = b"GET http://user@example.org:8080/a?b=1 HTTP/1.1\r\nHost: example.org\r\nProxy-Connection: keep-alive\r\nConnection: keep-alive\r\nAccept: */*\r\n\r\n";
        let (h, p, head) = parse_http_proxy_request(req).unwrap();
        let head = String::from_utf8(head.unwrap()).unwrap();
        assert_eq!((h.as_str(), p), ("example.org", 8080));
        assert!(head.starts_with("GET /a?b=1 HTTP/1.1\r\n"));
        assert!(head.contains("Host: example.org\r\n") && head.contains("Accept: */*\r\n"));
        assert!(!head.to_ascii_lowercase().contains("proxy-connection"));
        assert!(head.ends_with("Connection: close\r\n\r\n"));

        assert!(parse_http_proxy_request(b"GET https://x/ HTTP/1.1\r\n\r\n").is_err());
        assert!(parse_http_proxy_request(b"garbage\r\n\r\n").is_err());
    }

    #[test]
    fn pac_spreads_hosts_and_never_falls_back() {
        let s = pac_script(&[1001, 1002, 1003, 1004]);
        assert!(s.contains("[1001,1002,1003,1004]"));
        assert!(s.contains("SOCKS5 127.0.0.1:"));
        assert!(!s.contains("; DIRECT"), "proxy'ye ulaşılamazsa doğrudana düşmemeli");
        let a = browser_args(&[1001, 1002], true);
        assert!(a.contains("--proxy-pac-url=\"data:application/x-ns-proxy-autoconfig;base64,"));
        assert!(a.contains("~NOTFOUND"), "PAC olsa da yerel DNS kapalı kalmalı");
    }

    #[test]
    fn args_force_remote_dns() {
        let a = browser_args(&[1234], true);
        assert!(a.contains("socks5://127.0.0.1:1234"));
        assert!(a.contains("~NOTFOUND"));
        assert!(a.contains("EXCLUDE 127.0.0.1"), "proxy adresi DNS kuralından hariç tutulmalı");
        assert!(a.contains("disable_non_proxied_udp"));
        assert!(a.contains("1234 --host-resolver-rules"), "argümanlar boşlukla ayrılmalı: {a}");
    }
}
