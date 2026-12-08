//! Anti-DPI: Derin paket incelemesi (DPI) yapan ağlar, TLS el sıkışmasının ilk paketindeki (ClientHello)
//! SNI alanından hangi siteye gidildiğini okuyup bağlantıyı keser. Burada ilk paketi alan adının ortasından
//! bölüyoruz; sunucu parçaları birleştirir ama tek paketlik bakan DPI alan adını göremez.
//!
//!  * `tlsrec`: ClientHello iki ayrı TLS kaydına bölünür (TLS standardı buna izin verir).
//!  * `split`:  parçalar ayrı TCP segmentlerinde, aralarında kısa bir beklemeyle gönderilir.
//!  * İkisi birlikte (varsayılan) en geniş kapsamı verir.
//!
//! Düz HTTP'de (80) ilk istek "Host:" başlığının ortasından bölünür.

use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Method {
    pub tls_records: bool,
    pub tcp_split: bool,
}

impl Method {
    pub fn parse(s: &str) -> Self {
        let s = s.to_ascii_lowercase();
        let m = Method { tls_records: s.contains("tlsrec"), tcp_split: s.contains("split") };
        if !m.tls_records && !m.tcp_split { Method { tls_records: true, tcp_split: true } } else { m }
    }
}

/// ClientHello gövdesi (5 baytlık kayıt başlığından sonrası) içinde sunucu adının başladığı konum ve uzunluğu.
pub fn find_sni(hs: &[u8]) -> Option<(usize, usize)> {
    // handshake: tip(1)=1, uzunluk(3), sürüm(2), rastgele(32)
    if *hs.first()? != 1 {
        return None;
    }
    let mut i = 4 + 2 + 32;
    let sid = *hs.get(i)? as usize;
    i += 1 + sid;
    let cs = u16::from_be_bytes([*hs.get(i)?, *hs.get(i + 1)?]) as usize;
    i += 2 + cs;
    let comp = *hs.get(i)? as usize;
    i += 1 + comp;
    let ext_total = u16::from_be_bytes([*hs.get(i)?, *hs.get(i + 1)?]) as usize;
    i += 2;
    let end = (i + ext_total).min(hs.len());
    while i + 4 <= end {
        let typ = u16::from_be_bytes([hs[i], hs[i + 1]]);
        let len = u16::from_be_bytes([hs[i + 2], hs[i + 3]]) as usize;
        let data = i + 4;
        if typ == 0 {
            // server_name: liste uzunluğu(2), ad tipi(1), ad uzunluğu(2), ad
            let name_len = u16::from_be_bytes([*hs.get(data + 3)?, *hs.get(data + 4)?]) as usize;
            let start = data + 5;
            if start + name_len <= hs.len() {
                return Some((start, name_len));
            }
            return None;
        }
        i = data + len;
    }
    None
}

/// Bölme noktası: alan adının ortası; SNI bulunamazsa ilk baytın hemen sonrası.
pub fn split_point(hs: &[u8]) -> usize {
    match find_sni(hs) {
        Some((start, len)) if len >= 2 => start + len / 2,
        Some((start, _)) => start,
        None => 1.min(hs.len()),
    }
    .clamp(1, hs.len().saturating_sub(1).max(1))
}

/// TLS kaydını alan adının ortasından iki parçaya ayırır. Dönen her parça ayrı yazılmalıdır.
pub fn fragment_client_hello(record: &[u8], method: Method) -> Vec<Vec<u8>> {
    if record.len() < 6 || record[0] != 0x16 {
        return vec![record.to_vec()];
    }
    let (header, body) = record.split_at(5);
    let cut = split_point(body);
    if method.tls_records {
        let mk = |part: &[u8]| {
            let mut v = Vec::with_capacity(5 + part.len());
            v.extend_from_slice(&[0x16, header[1], header[2]]);
            v.extend_from_slice(&(part.len() as u16).to_be_bytes());
            v.extend_from_slice(part);
            v
        };
        vec![mk(&body[..cut]), mk(&body[cut..])]
    } else {
        let at = 5 + cut;
        vec![record[..at].to_vec(), record[at..].to_vec()]
    }
}

/// Düz HTTP isteğini "Host:" değerinin ortasından böler.
pub fn fragment_http(first: &[u8]) -> Vec<Vec<u8>> {
    let lower: Vec<u8> = first.iter().map(|b| b.to_ascii_lowercase()).collect();
    match lower.windows(5).position(|w| w == b"host:") {
        Some(p) if p + 8 < first.len() => vec![first[..p + 8].to_vec(), first[p + 8..].to_vec()],
        _ => vec![first.to_vec()],
    }
}

/// İstemciden gelen ilk veriyi okuyup bölerek sunucuya yazar; sonrası olağan kopyalamadır.
pub async fn send_first_flight<C, S>(client: &mut C, server: &mut S, method: Method) -> std::io::Result<()>
where
    C: AsyncRead + Unpin,
    S: AsyncWrite + Unpin,
{
    let mut head = [0u8; 5];
    let n = tokio::time::timeout(Duration::from_secs(10), client.read(&mut head)).await??;
    if n == 0 {
        return Ok(());
    }
    let pieces = if head[0] == 0x16 {
        // TLS: kaydın tamamını topla.
        let mut have = n;
        while have < 5 {
            let m = client.read(&mut head[have..]).await?;
            if m == 0 {
                break;
            }
            have += m;
        }
        let len = u16::from_be_bytes([head[3], head[4]]) as usize;
        let mut rec = Vec::with_capacity(5 + len);
        rec.extend_from_slice(&head[..have]);
        rec.resize(5 + len, 0);
        client.read_exact(&mut rec[have.max(5)..]).await?;
        fragment_client_hello(&rec, method)
    } else {
        let mut buf = vec![0u8; 4096];
        buf[..n].copy_from_slice(&head[..n]);
        let more = tokio::time::timeout(Duration::from_millis(30), client.read(&mut buf[n..])).await;
        let total = n + more.ok().and_then(|r| r.ok()).unwrap_or(0);
        fragment_http(&buf[..total])
    };

    for (i, p) in pieces.iter().enumerate() {
        if i > 0 && method.tcp_split {
            tokio::time::sleep(Duration::from_millis(8)).await;
        }
        server.write_all(p).await?;
        server.flush().await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "example.com" için en küçük geçerli ClientHello kaydı.
    fn hello(host: &str) -> Vec<u8> {
        let mut ext = vec![0, 0]; // server_name
        let name = host.as_bytes();
        let list_len = (3 + name.len()) as u16;
        ext.extend_from_slice(&(list_len + 2).to_be_bytes());
        ext.extend_from_slice(&list_len.to_be_bytes());
        ext.push(0);
        ext.extend_from_slice(&(name.len() as u16).to_be_bytes());
        ext.extend_from_slice(name);

        let mut body = vec![3, 3];
        body.extend_from_slice(&[7; 32]);
        body.push(0); // oturum kimliği yok
        body.extend_from_slice(&[0, 2, 0x13, 0x01]); // bir şifre takımı
        body.extend_from_slice(&[1, 0]); // sıkıştırma yok
        body.extend_from_slice(&(ext.len() as u16).to_be_bytes());
        body.extend_from_slice(&ext);

        let mut hs = vec![1];
        hs.extend_from_slice(&(body.len() as u32).to_be_bytes()[1..]);
        hs.extend_from_slice(&body);

        let mut rec = vec![0x16, 3, 1];
        rec.extend_from_slice(&(hs.len() as u16).to_be_bytes());
        rec.extend_from_slice(&hs);
        rec
    }

    #[test]
    fn finds_sni() {
        let r = hello("example.com");
        let (start, len) = find_sni(&r[5..]).unwrap();
        assert_eq!(&r[5 + start..5 + start + len], b"example.com");
    }

    #[test]
    fn tls_record_split_hides_full_name() {
        let r = hello("yasakli-site.com");
        let parts = fragment_client_hello(&r, Method::parse("tlsrec"));
        assert_eq!(parts.len(), 2);
        for p in &parts {
            assert_eq!(p[0], 0x16);
            assert_eq!(u16::from_be_bytes([p[3], p[4]]) as usize, p.len() - 5);
            assert!(!p.windows(16).any(|w| w == b"yasakli-site.com"), "tam ad tek parçada görünmemeli");
        }
        // Gövdeler birleşince orijinal el sıkışma çıkmalı.
        let joined: Vec<u8> = parts.iter().flat_map(|p| p[5..].to_vec()).collect();
        assert_eq!(joined, r[5..].to_vec());
    }

    #[test]
    fn tcp_split_keeps_bytes() {
        let r = hello("yasakli-site.com");
        let parts = fragment_client_hello(&r, Method::parse("split"));
        assert_eq!(parts.concat(), r);
        assert!(!parts[0].windows(16).any(|w| w == b"yasakli-site.com"));
    }

    #[test]
    fn http_host_split() {
        let req = b"GET / HTTP/1.1\r\nHost: yasakli-site.com\r\n\r\n";
        let parts = fragment_http(req);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts.concat(), req.to_vec());
    }

    #[test]
    fn garbage_is_passed_through() {
        assert_eq!(fragment_client_hello(&[1, 2, 3], Method::parse("")).len(), 1);
        assert_eq!(split_point(&[1]), 1);
    }
}
