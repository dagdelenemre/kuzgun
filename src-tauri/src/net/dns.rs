//! DNS: tel biçimi (wire format) sorgu üretme/çözme + DNS-over-HTTPS istemcisi (RFC 8484).
//! ISS'nin DNS sunucusu hiç kullanılmaz: sorgular şifreli HTTPS üzerinden gider.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const TYPE_A: u16 = 1;
pub const TYPE_AAAA: u16 = 28;

/// Tek soru içeren standart sorgu paketi (RFC 8484 önerisiyle kimlik 0).
pub fn build_query(host: &str, qtype: u16, id: u16) -> Vec<u8> {
    let mut p = Vec::with_capacity(32 + host.len());
    p.extend_from_slice(&id.to_be_bytes());
    p.extend_from_slice(&[0x01, 0x00]); // RD=1
    p.extend_from_slice(&[0, 1, 0, 0, 0, 0, 0, 0]); // QD=1, AN=NS=AR=0
    for label in host.trim_end_matches('.').split('.') {
        let l = label.as_bytes();
        p.push(l.len().min(63) as u8);
        p.extend_from_slice(&l[..l.len().min(63)]);
    }
    p.push(0);
    p.extend_from_slice(&qtype.to_be_bytes());
    p.extend_from_slice(&1u16.to_be_bytes()); // IN
    p
}

fn skip_name(buf: &[u8], mut i: usize) -> Option<usize> {
    loop {
        let len = *buf.get(i)? as usize;
        if len == 0 {
            return Some(i + 1);
        }
        if len & 0xC0 == 0xC0 {
            return Some(i + 2); // sıkıştırma işaretçisi
        }
        i += 1 + len;
    }
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]))
}

/// Yanıttan A/AAAA adreslerini ve en küçük TTL'yi çıkarır.
pub fn parse_response(buf: &[u8]) -> Option<(Vec<IpAddr>, u32)> {
    if buf.len() < 12 {
        return None;
    }
    let rcode = buf[3] & 0x0F;
    if rcode != 0 && rcode != 3 {
        return None;
    }
    let qd = u16_at(buf, 4)? as usize;
    let an = u16_at(buf, 6)? as usize;
    let mut i = 12;
    for _ in 0..qd {
        i = skip_name(buf, i)? + 4;
    }
    let mut ips = vec![];
    let mut ttl_min = u32::MAX;
    for _ in 0..an {
        i = skip_name(buf, i)?;
        let typ = u16_at(buf, i)?;
        let ttl = u32::from_be_bytes([*buf.get(i + 4)?, *buf.get(i + 5)?, *buf.get(i + 6)?, *buf.get(i + 7)?]);
        let rdlen = u16_at(buf, i + 8)? as usize;
        let data = buf.get(i + 10..i + 10 + rdlen)?;
        match (typ, rdlen) {
            (TYPE_A, 4) => ips.push(IpAddr::from([data[0], data[1], data[2], data[3]])),
            (TYPE_AAAA, 16) => {
                let mut a = [0u8; 16];
                a.copy_from_slice(data);
                ips.push(IpAddr::from(a));
            }
            _ => {}
        }
        if typ == TYPE_A || typ == TYPE_AAAA {
            ttl_min = ttl_min.min(ttl);
        }
        i += 10 + rdlen;
    }
    Some((ips, if ttl_min == u32::MAX { 300 } else { ttl_min }))
}

pub struct Doh {
    client: reqwest::Client,
    servers: Mutex<Vec<String>>,
    cache: Mutex<HashMap<String, (Vec<IpAddr>, Instant)>>,
}

impl Doh {
    pub fn new(servers: Vec<String>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(6))
            .pool_idle_timeout(Duration::from_secs(90))
            .no_proxy()
            .build()
            .expect("DoH istemcisi");
        Doh { client, servers: Mutex::new(servers), cache: Mutex::new(HashMap::new()) }
    }

    pub fn set_servers(&self, servers: Vec<String>) {
        *self.servers.lock().unwrap() = servers;
        self.cache.lock().unwrap().clear();
    }

    async fn query_one(&self, server: &str, host: &str, qtype: u16) -> Result<(Vec<IpAddr>, u32), String> {
        let body = build_query(host, qtype, 0);
        let resp = self
            .client
            .post(server)
            .header("content-type", "application/dns-message")
            .header("accept", "application/dns-message")
            .body(body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("DoH HTTP {}", resp.status()));
        }
        let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
        parse_response(&bytes).ok_or_else(|| "DoH yanıtı çözülemedi".into())
    }

    /// IPv4 adresleri önce gelir (IPv6 her ağda yönlendirilmeyebilir).
    pub async fn resolve(&self, host: &str) -> Result<Vec<IpAddr>, String> {
        if let Ok(ip) = host.trim_matches(|c| c == '[' || c == ']').parse::<IpAddr>() {
            return Ok(vec![ip]);
        }
        let key = host.to_ascii_lowercase();
        if let Some((ips, exp)) = self.cache.lock().unwrap().get(&key) {
            if *exp > Instant::now() {
                return Ok(ips.clone());
            }
        }
        let servers = self.servers.lock().unwrap().clone();
        let mut last_err = "DoH sunucusu tanımlı değil".to_string();
        for s in &servers {
            let (a, aaaa) = tokio::join!(self.query_one(s, &key, TYPE_A), self.query_one(s, &key, TYPE_AAAA));
            match (a, aaaa) {
                (Err(e), Err(_)) => last_err = e,
                (a, aaaa) => {
                    let mut ips = vec![];
                    let mut ttl = 3600u32;
                    for (list, t) in [a, aaaa].into_iter().flatten() {
                        ips.extend(list);
                        ttl = ttl.min(t);
                    }
                    ips.sort_by_key(|ip| ip.is_ipv6());
                    if ips.is_empty() {
                        // Bu sunucu boş döndü (geçici hata ya da yalnızca CNAME): sıradakini dene.
                        last_err = format!("{host}: adres bulunamadı");
                        continue;
                    }
                    let ttl = Duration::from_secs(ttl.clamp(30, 3600) as u64);
                    self.cache.lock().unwrap().insert(key, (ips.clone(), Instant::now() + ttl));
                    return Ok(ips);
                }
            }
        }
        Err(last_err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_layout() {
        let q = build_query("example.com", TYPE_A, 0);
        assert_eq!(&q[12..25], b"\x07example\x03com\x00");
        assert_eq!(&q[25..29], &[0, 1, 0, 1]);
    }

    #[test]
    fn parses_answer_with_compression() {
        let mut r = build_query("example.com", TYPE_A, 0);
        r[2] = 0x81;
        r[3] = 0x80; // yanıt, hata yok
        r[7] = 1; // AN=1
        // ad: 0xC00C işaretçisi, tip A, sınıf IN, TTL 120, uzunluk 4, 93.184.216.34
        r.extend_from_slice(&[0xC0, 0x0C, 0, 1, 0, 1, 0, 0, 0, 120, 0, 4, 93, 184, 216, 34]);
        let (ips, ttl) = parse_response(&r).unwrap();
        assert_eq!(ips, vec!["93.184.216.34".parse::<IpAddr>().unwrap()]);
        assert_eq!(ttl, 120);
    }

    #[test]
    fn truncated_is_none() {
        assert!(parse_response(&[0, 1, 2]).is_none());
    }
}
