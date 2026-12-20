//! WireGuard modu, tamamen kullanıcı alanında: sistem VPN'i / sürücü kurmadan yalnızca tarayıcı trafiği tünele girer.
//!
//!  boringtun → WireGuard şifreleme ve oturum (Noise IK)
//!  smoltcp   → tünel içindeki sanal ağ kartı için TCP/IP yığını
//!
//! Tarayıcıdan gelen her SOCKS bağlantısı tünel içinde bir TCP soketine dönüşür. Alan adları tünel içindeki
//! DNS sunucusuna (yapılandırmadaki `DNS =`, yoksa 1.1.1.1) UDP ile sorulur: DNS de tünelden çıkar.

use base64::Engine;
use boringtun::noise::{Tunn, TunnResult};
use boringtun::x25519::{PublicKey, StaticSecret};
use serde::Serialize;
use smoltcp::iface::{Config, Interface, SocketHandle, SocketSet};
use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::socket::{tcp, udp};
use smoltcp::time::Instant as SInstant;
use smoltcp::wire::{HardwareAddress, IpAddress, IpCidr, IpEndpoint};
use std::collections::VecDeque;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
use tokio::sync::{Notify, mpsc, oneshot, watch};

use super::dns;

// ─────────────────────────────── yapılandırma ───────────────────────────────

#[derive(Debug, Clone)]
pub struct WgConf {
    pub private_key: [u8; 32],
    pub addresses: Vec<(IpAddr, u8)>,
    pub dns: Vec<IpAddr>,
    pub peer_public: [u8; 32],
    pub preshared: Option<[u8; 32]>,
    pub endpoint: String,
    pub keepalive: Option<u16>,
    pub mtu: usize,
}

fn key(s: &str) -> Result<[u8; 32], String> {
    let v =
        base64::engine::general_purpose::STANDARD.decode(s.trim()).map_err(|_| "anahtar base64 değil".to_string())?;
    v.try_into().map_err(|_| "anahtar 32 bayt olmalı".to_string())
}

/// Standart wg-quick .conf biçimini okur.
pub fn parse_conf(text: &str) -> Result<WgConf, String> {
    let (mut pk, mut peer, mut psk, mut ep, mut ka) = (None, None, None, None, None);
    let (mut addrs, mut dns_list, mut mtu) = (vec![], vec![], 1420usize);
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        match k.as_str() {
            "privatekey" => pk = Some(key(v)?),
            "publickey" => peer = Some(key(v)?),
            "presharedkey" => psk = Some(key(v)?),
            "endpoint" => ep = Some(v.to_string()),
            "persistentkeepalive" => ka = v.parse().ok(),
            "mtu" => mtu = v.parse().unwrap_or(1420),
            "address" => {
                for a in v.split(',') {
                    let (ip, pre) = a.trim().split_once('/').unwrap_or((a.trim(), ""));
                    let ip: IpAddr = ip.parse().map_err(|_| format!("geçersiz adres: {a}"))?;
                    let pre = pre.parse().unwrap_or(if ip.is_ipv4() { 32 } else { 128 });
                    addrs.push((ip, pre));
                }
            }
            "dns" => dns_list.extend(v.split(',').filter_map(|d| d.trim().parse::<IpAddr>().ok())),
            _ => {}
        }
    }
    Ok(WgConf {
        private_key: pk.ok_or("[Interface] PrivateKey eksik")?,
        addresses: if addrs.is_empty() { return Err("[Interface] Address eksik".into()) } else { addrs },
        dns: dns_list,
        peer_public: peer.ok_or("[Peer] PublicKey eksik")?,
        preshared: psk,
        endpoint: ep.ok_or("[Peer] Endpoint eksik")?,
        keepalive: ka,
        mtu: mtu.clamp(576, 1500),
    })
}

// ─────────────────────────────── sanal ağ kartı ───────────────────────────────

struct VDev {
    rx: VecDeque<Vec<u8>>,
    tx: VecDeque<Vec<u8>>,
    mtu: usize,
}

struct RxT(Vec<u8>);
impl RxToken for RxT {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(&self.0)
    }
}

struct TxT<'a>(&'a mut VecDeque<Vec<u8>>);
impl TxToken for TxT<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, len: usize, f: F) -> R {
        let mut b = vec![0u8; len];
        let r = f(&mut b);
        self.0.push_back(b);
        r
    }
}

impl Device for VDev {
    type RxToken<'a>
        = RxT
    where
        Self: 'a;
    type TxToken<'a>
        = TxT<'a>
    where
        Self: 'a;

    fn receive(&mut self, _t: SInstant) -> Option<(RxT, TxT<'_>)> {
        let p = self.rx.pop_front()?;
        Some((RxT(p), TxT(&mut self.tx)))
    }
    fn transmit(&mut self, _t: SInstant) -> Option<TxT<'_>> {
        Some(TxT(&mut self.tx))
    }
    fn capabilities(&self) -> DeviceCapabilities {
        let mut c = DeviceCapabilities::default();
        c.medium = Medium::Ip;
        c.max_transmission_unit = self.mtu;
        c
    }
}

// ─────────────────────────────── çalışma döngüsü ───────────────────────────────

enum Cmd {
    Connect { ip: IpAddr, port: u16, reply: oneshot::Sender<Result<DuplexStream, String>> },
    Dns { host: String, server: IpAddr, reply: oneshot::Sender<Result<Vec<IpAddr>, String>> },
}

struct Conn {
    handle: SocketHandle,
    to_net: mpsc::Receiver<Vec<u8>>,
    pending: Vec<u8>,
    from_net: Option<mpsc::Sender<Vec<u8>>>,
    reply: Option<(oneshot::Sender<Result<DuplexStream, String>>, DuplexStream)>,
    deadline: Instant,
    app_closed: bool,
}

struct DnsQ {
    handle: SocketHandle,
    host: String,
    server: IpAddr,
    sent: bool,
    reply: Option<oneshot::Sender<Result<Vec<IpAddr>, String>>>,
    deadline: Instant,
    ips: Vec<IpAddr>,
    answered: u8,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct WgStatus {
    /// off | connecting | ready | error
    pub state: &'static str,
    pub message: String,
}

struct Running {
    cmd: mpsc::UnboundedSender<Cmd>,
    stop: watch::Sender<bool>,
    dns: IpAddr,
}

pub struct Wg {
    app: AppHandle,
    running: Mutex<Option<Running>>,
    status: Arc<Mutex<WgStatus>>,
}

fn now_s(start: Instant) -> SInstant {
    SInstant::from_micros(start.elapsed().as_micros() as i64)
}

impl Wg {
    pub fn new(app: AppHandle) -> Self {
        Wg {
            app,
            running: Mutex::new(None),
            status: Arc::new(Mutex::new(WgStatus { state: "off", message: String::new() })),
        }
    }

    pub fn status(&self) -> WgStatus {
        self.status.lock().unwrap().clone()
    }

    fn set_status(app: &AppHandle, st: &Arc<Mutex<WgStatus>>, state: &'static str, message: String) {
        let s = WgStatus { state, message };
        *st.lock().unwrap() = s.clone();
        let _ = app.emit("wg-status", s);
    }

    pub fn stop(&self) {
        if let Some(r) = self.running.lock().unwrap().take() {
            let _ = r.stop.send(true);
        }
        Self::set_status(&self.app, &self.status, "off", String::new());
    }

    /// Yapılandırmayı okuyup tüneli başlatır (zaten çalışıyorsa bir şey yapmaz).
    pub fn start(&self, path: &str) {
        let mut guard = self.running.lock().unwrap();
        if guard.is_some() {
            return;
        }
        let conf = if path.trim().is_empty() {
            Err("config.toml içinde network.wireguard_config ile bir .conf dosyası göster".to_string())
        } else {
            std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}")).and_then(|t| parse_conf(&t))
        };
        let conf = match conf {
            Ok(c) => c,
            Err(e) => return Self::set_status(&self.app, &self.status, "error", e),
        };
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (stop_tx, stop_rx) = watch::channel(false);
        let dns = conf.dns.first().copied().unwrap_or(IpAddr::from([1, 1, 1, 1]));
        *guard = Some(Running { cmd: cmd_tx, stop: stop_tx, dns });
        Self::set_status(&self.app, &self.status, "connecting", conf.endpoint.clone());

        let (app, st) = (self.app.clone(), self.status.clone());
        tauri::async_runtime::spawn(async move {
            if let Err(e) = run(conf, cmd_rx, stop_rx, app.clone(), st.clone()).await {
                Self::set_status(&app, &st, "error", e);
            }
        });
    }

    pub async fn connect(&self, host: &str, port: u16) -> Result<DuplexStream, String> {
        let (cmd, dns_server) = {
            let g = self.running.lock().unwrap();
            let r = g.as_ref().ok_or_else(|| {
                let s = self.status.lock().unwrap();
                if s.message.is_empty() { "WireGuard çalışmıyor".to_string() } else { s.message.clone() }
            })?;
            (r.cmd.clone(), r.dns)
        };
        let ip = match host.trim_matches(|c| c == '[' || c == ']').parse::<IpAddr>() {
            Ok(ip) => ip,
            Err(_) => {
                let (tx, rx) = oneshot::channel();
                cmd.send(Cmd::Dns { host: host.to_string(), server: dns_server, reply: tx })
                    .map_err(|_| "tünel kapandı")?;
                let ips = rx.await.map_err(|_| "tünel kapandı")??;
                *ips.first().ok_or_else(|| format!("{host}: adres bulunamadı"))?
            }
        };
        let (tx, rx) = oneshot::channel();
        cmd.send(Cmd::Connect { ip, port, reply: tx }).map_err(|_| "tünel kapandı")?;
        rx.await.map_err(|_| "tünel kapandı".to_string())?
    }
}

async fn bridge(
    mut app_side: DuplexStream,
    to_net: mpsc::Sender<Vec<u8>>,
    mut from_net: mpsc::Receiver<Vec<u8>>,
    notify: Arc<Notify>,
) {
    let mut buf = vec![0u8; 16 * 1024];
    loop {
        tokio::select! {
            r = app_side.read(&mut buf) => match r {
                Ok(0) | Err(_) => { let _ = to_net.send(Vec::new()).await; notify.notify_one(); break; }
                Ok(n) => { if to_net.send(buf[..n].to_vec()).await.is_err() { break; } notify.notify_one(); }
            },
            d = from_net.recv() => match d {
                Some(d) => if app_side.write_all(&d).await.is_err() { break; },
                None => break,
            },
        }
    }
}

async fn run(
    conf: WgConf,
    mut cmd_rx: mpsc::UnboundedReceiver<Cmd>,
    mut stop_rx: watch::Receiver<bool>,
    app: AppHandle,
    status: Arc<Mutex<WgStatus>>,
) -> Result<(), String> {
    // Uç nokta: alan adıysa DoH ile (doğrudan) çözülür.
    let (ep_host, ep_port) = conf.endpoint.rsplit_once(':').ok_or("Endpoint host:port olmalı")?;
    let ep_port: u16 = ep_port.parse().map_err(|_| "Endpoint portu geçersiz")?;
    let ep_ip = match ep_host.trim_matches(|c| c == '[' || c == ']').parse::<IpAddr>() {
        Ok(ip) => ip,
        Err(_) => *super::get().doh.resolve(ep_host).await?.first().ok_or("Endpoint çözülemedi")?,
    };
    let endpoint = SocketAddr::new(ep_ip, ep_port);
    let udp = tokio::net::UdpSocket::bind(if ep_ip.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" })
        .await
        .map_err(|e| e.to_string())?;
    udp.connect(endpoint).await.map_err(|e| e.to_string())?;

    let mut tunn = Tunn::new(
        StaticSecret::from(conf.private_key),
        PublicKey::from(conf.peer_public),
        conf.preshared,
        conf.keepalive.or(Some(25)),
        rand::random::<u32>() >> 8,
        None,
    );

    let start = Instant::now();
    let mut dev = VDev { rx: VecDeque::new(), tx: VecDeque::new(), mtu: conf.mtu };
    let mut iface = Interface::new(Config::new(HardwareAddress::Ip), &mut dev, now_s(start));
    iface.update_ip_addrs(|a| {
        for (ip, pre) in &conf.addresses {
            let _ = a.push(IpCidr::new(IpAddress::from(*ip), *pre));
        }
    });
    for (ip, _) in &conf.addresses {
        match ip {
            IpAddr::V4(v4) => {
                let _ = iface.routes_mut().add_default_ipv4_route(*v4);
            }
            IpAddr::V6(v6) => {
                let _ = iface.routes_mut().add_default_ipv6_route(*v6);
            }
        }
    }

    let mut sockets = SocketSet::new(vec![]);
    let mut conns: Vec<Conn> = vec![];
    let mut queries: Vec<DnsQ> = vec![];
    // Tünelde adresi olmayan aileye (çoğunlukla IPv6) bağlanılamaz: DNS yanıtlarından yalnızca kullanılabilirler alınır.
    let has_v4 = conf.addresses.iter().any(|(ip, _)| ip.is_ipv4());
    let has_v6 = conf.addresses.iter().any(|(ip, _)| ip.is_ipv6());
    let notify = Arc::new(Notify::new());
    let mut obuf = vec![0u8; 65536];
    let mut rbuf = vec![0u8; 65536];
    let mut next_port: u16 = 40000 + (rand::random::<u16>() % 20000);
    let mut ready = false;
    let mut last_timer = Instant::now();
    // select! içinde alınan komutlar bir sonraki turda işlenir.
    let mut inbox: VecDeque<Cmd> = VecDeque::new();

    // El sıkışmayı hemen başlat.
    if let TunnResult::WriteToNetwork(p) = tunn.format_handshake_initiation(&mut obuf, false) {
        let _ = udp.send(p).await;
    }

    loop {
        // 1) Gelen UDP datagramları → çöz → sanal karta.
        loop {
            match udp.try_recv(&mut rbuf) {
                Ok(n) => {
                    let mut first = true;
                    loop {
                        let res = if first {
                            tunn.decapsulate(None, &rbuf[..n], &mut obuf)
                        } else {
                            tunn.decapsulate(None, &[], &mut obuf)
                        };
                        first = false;
                        match res {
                            TunnResult::WriteToNetwork(p) => {
                                let _ = udp.try_send(p);
                            }
                            TunnResult::WriteToTunnelV4(p, _) | TunnResult::WriteToTunnelV6(p, _) => {
                                dev.rx.push_back(p.to_vec());
                                break;
                            }
                            _ => break,
                        }
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
        if !ready && tunn.stats().0.is_some() {
            ready = true;
            Wg::set_status(&app, &status, "ready", conf.endpoint.clone());
        }

        // 2) Komutlar.
        while let Some(c) = inbox.pop_front().or_else(|| cmd_rx.try_recv().ok()) {
            match c {
                Cmd::Connect { ip, port, reply } => {
                    let mut sock = tcp::Socket::new(
                        tcp::SocketBuffer::new(vec![0; 256 * 1024]),
                        tcp::SocketBuffer::new(vec![0; 256 * 1024]),
                    );
                    next_port = if next_port >= 65000 { 40000 } else { next_port + 1 };
                    if let Err(e) = sock.connect(iface.context(), IpEndpoint::new(IpAddress::from(ip), port), next_port)
                    {
                        let _ = reply.send(Err(format!("tünel içi bağlantı: {e}")));
                        continue;
                    }
                    let handle = sockets.add(sock);
                    let (app_side, our_side) = tokio::io::duplex(256 * 1024);
                    let (to_net_tx, to_net_rx) = mpsc::channel(64);
                    let (from_net_tx, from_net_rx) = mpsc::channel(64);
                    tokio::spawn(bridge(our_side, to_net_tx, from_net_rx, notify.clone()));
                    conns.push(Conn {
                        handle,
                        to_net: to_net_rx,
                        pending: vec![],
                        from_net: Some(from_net_tx),
                        reply: Some((reply, app_side)),
                        deadline: Instant::now() + Duration::from_secs(20),
                        app_closed: false,
                    });
                }
                Cmd::Dns { host, server, reply } => {
                    let mut sock = udp::Socket::new(
                        udp::PacketBuffer::new(vec![udp::PacketMetadata::EMPTY; 4], vec![0; 4096]),
                        udp::PacketBuffer::new(vec![udp::PacketMetadata::EMPTY; 4], vec![0; 4096]),
                    );
                    next_port = if next_port >= 65000 { 40000 } else { next_port + 1 };
                    let _ = sock.bind(next_port);
                    let handle = sockets.add(sock);
                    queries.push(DnsQ {
                        handle,
                        host,
                        server,
                        sent: false,
                        reply: Some(reply),
                        deadline: Instant::now() + Duration::from_secs(8),
                        ips: vec![],
                        answered: 0,
                    });
                }
            }
        }

        // 3) Uygulama → tünel verisi.
        for c in conns.iter_mut() {
            let sock = sockets.get_mut::<tcp::Socket>(c.handle);
            loop {
                if c.pending.is_empty() {
                    match c.to_net.try_recv() {
                        Ok(d) if d.is_empty() => {
                            c.app_closed = true;
                            sock.close();
                            break;
                        }
                        Ok(d) => c.pending = d,
                        Err(_) => break,
                    }
                }
                if !sock.can_send() {
                    break;
                }
                match sock.send_slice(&c.pending) {
                    Ok(n) => {
                        c.pending.drain(..n);
                        if !c.pending.is_empty() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }
        for q in queries.iter_mut().filter(|q| !q.sent) {
            let sock = sockets.get_mut::<udp::Socket>(q.handle);
            let to = IpEndpoint::new(IpAddress::from(q.server), 53);
            let a = sock.send_slice(&dns::build_query(&q.host, dns::TYPE_A, rand::random()), to);
            let b = sock.send_slice(&dns::build_query(&q.host, dns::TYPE_AAAA, rand::random()), to);
            q.sent = a.is_ok() && b.is_ok();
        }

        iface.poll(now_s(start), &mut dev, &mut sockets);

        // 4) Tünel → uygulama verisi, bağlantı durumları.
        conns.retain_mut(|c| {
            let sock = sockets.get_mut::<tcp::Socket>(c.handle);
            if let Some((_, _)) = &c.reply {
                if sock.state() == tcp::State::Established {
                    let (tx, app_side) = c.reply.take().unwrap();
                    let _ = tx.send(Ok(app_side));
                } else if !sock.is_open() || Instant::now() > c.deadline {
                    let (tx, _) = c.reply.take().unwrap();
                    let _ = tx.send(Err("tünel içinde bağlantı kurulamadı".into()));
                    sockets.remove(c.handle);
                    return false;
                }
            }
            // Bağlantı kurulmadan (SynSent) may_recv() false döner: o anda uygulamaya EOF verilmemeli, yoksa köprü
            // kapanır ve bağlantı kurulunca tarayıcı boş bir akış alır. Bu yüzden yalnızca teslim edilmiş bağlantılara bakılır.
            if c.reply.is_some() {
                return true;
            }
            if let Some(tx) = &c.from_net {
                while sock.can_recv() {
                    let permit = match tx.try_reserve() {
                        Ok(p) => p,
                        Err(_) => break, // uygulama yavaş: geri basınç
                    };
                    let mut chunk = vec![0u8; 16 * 1024];
                    match sock.recv_slice(&mut chunk) {
                        Ok(n) if n > 0 => {
                            chunk.truncate(n);
                            permit.send(chunk);
                        }
                        _ => break,
                    }
                }
                if !sock.may_recv() && !sock.can_recv() {
                    c.from_net = None; // uygulamaya EOF
                }
            }
            if sock.state() == tcp::State::Closed || (c.app_closed && c.from_net.is_none() && !sock.is_active()) {
                sockets.remove(c.handle);
                return false;
            }
            true
        });
        queries.retain_mut(|q| {
            let sock = sockets.get_mut::<udp::Socket>(q.handle);
            let mut buf = [0u8; 2048];
            while let Ok((n, _)) = sock.recv_slice(&mut buf) {
                if let Some((ips, _)) = dns::parse_response(&buf[..n]) {
                    q.ips.extend(ips.into_iter().filter(|i| if i.is_ipv4() { has_v4 } else { has_v6 }));
                }
                q.answered += 1;
            }
            let done = q.answered >= 2 || (!q.ips.is_empty() && q.answered >= 1);
            if done || Instant::now() > q.deadline {
                if let Some(r) = q.reply.take() {
                    let mut ips = std::mem::take(&mut q.ips);
                    ips.sort_by_key(|i| i.is_ipv6());
                    let _ = r.send(if ips.is_empty() {
                        Err(format!("{}: tünel DNS'i yanıt vermedi", q.host))
                    } else {
                        Ok(ips)
                    });
                }
                sockets.remove(q.handle);
                return false;
            }
            true
        });

        // 5) Sanal karttan çıkan paketler → şifrele → UDP.
        iface.poll(now_s(start), &mut dev, &mut sockets);
        while let Some(pkt) = dev.tx.pop_front() {
            if let TunnResult::WriteToNetwork(p) = tunn.encapsulate(&pkt, &mut obuf) {
                let _ = udp.try_send(p);
            }
        }

        // 6) WireGuard zamanlayıcıları (yeniden el sıkışma, keepalive).
        if last_timer.elapsed() >= Duration::from_millis(250) {
            last_timer = Instant::now();
            if let TunnResult::WriteToNetwork(p) = tunn.update_timers(&mut obuf) {
                let _ = udp.try_send(p);
            }
        }

        let delay = iface
            .poll_delay(now_s(start), &sockets)
            .map(|d| Duration::from_micros(d.total_micros()))
            .unwrap_or(Duration::from_millis(100))
            .min(Duration::from_millis(100));
        tokio::select! {
            _ = udp.readable() => {}
            c = cmd_rx.recv() => match c {
                Some(c) => inbox.push_back(c),
                None => return Ok(()),
            },
            _ = notify.notified() => {}
            _ = stop_rx.changed() => return Ok(()),
            _ = tokio::time::sleep(delay) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wg_quick_conf() {
        let k = base64::engine::general_purpose::STANDARD.encode([7u8; 32]);
        let text = format!(
            "[Interface]\nPrivateKey = {k}\nAddress = 10.66.0.2/32, fd00::2/128\nDNS = 10.66.0.1\n\n[Peer]\nPublicKey = {k}\nEndpoint = vpn.example.com:51820\nAllowedIPs = 0.0.0.0/0\nPersistentKeepalive = 25 # yorum\n"
        );
        let c = parse_conf(&text).unwrap();
        assert_eq!(c.addresses.len(), 2);
        assert_eq!(c.dns, vec!["10.66.0.1".parse::<IpAddr>().unwrap()]);
        assert_eq!(c.endpoint, "vpn.example.com:51820");
        assert_eq!(c.keepalive, Some(25));
        assert_eq!(c.mtu, 1420);
    }

    #[test]
    fn missing_key_is_error() {
        assert!(parse_conf("[Interface]\nAddress = 10.0.0.2/32").is_err());
    }
}
