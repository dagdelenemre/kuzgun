//! Siber güvenlik araçlarının arka ucu:
//!  * Başlık kuralları: sayfa isteklerinde başlık ekle/değiştir/sil (ör. Authorization, X-Forwarded-For).
//!  * Tekrarla (repeater): bir isteği elle düzenleyip yeniden gönder; çalışma alanının ağ yolundan geçer.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::time::{Duration, Instant};

// ─────────────────────────────── başlık kuralları ───────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HeaderRule {
    pub enabled: bool,
    /// "example.com" (alt alan adlarını da kapsar) ya da "*" (her yer)
    pub host: String,
    /// set | remove
    pub action: String,
    pub name: String,
    #[serde(default)]
    pub value: String,
}

static RULES: RwLock<Vec<HeaderRule>> = RwLock::new(Vec::new());
static RULES_FILE: RwLock<Option<PathBuf>> = RwLock::new(None);

pub fn load_rules(file: &Path) {
    *RULES_FILE.write().unwrap() = Some(file.to_path_buf());
    let rules: Vec<HeaderRule> =
        std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    *RULES.write().unwrap() = rules;
}

pub fn rules() -> Vec<HeaderRule> {
    RULES.read().unwrap().clone()
}

pub fn set_rules(rules: Vec<HeaderRule>) -> Result<(), String> {
    if let Some(f) = RULES_FILE.read().unwrap().as_ref() {
        let json = serde_json::to_vec_pretty(&rules).map_err(|e| e.to_string())?;
        crate::crypto::write_atomic(f, &json).map_err(|e| e.to_string())?;
    }
    *RULES.write().unwrap() = rules;
    Ok(())
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn has_active_rules() -> bool {
    RULES.read().unwrap().iter().any(|r| r.enabled && !r.name.trim().is_empty())
}

#[cfg_attr(not(windows), allow(dead_code))]
fn host_matches(url: &str, pattern: &str) -> bool {
    let p = pattern.trim().to_ascii_lowercase();
    if p.is_empty() || p == "*" {
        return true;
    }
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host =
        host.rsplit_once('@').map(|(_, h)| h).unwrap_or(host).split(':').next().unwrap_or("").to_ascii_lowercase();
    let p = p.trim_start_matches("*.");
    host == p || host.ends_with(&format!(".{p}"))
}

/// İsteğe uygulanacak değişiklikler: (ad, Some(değer)) = koy, (ad, None) = sil.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn changes_for(url: &str) -> Vec<(String, Option<String>)> {
    RULES
        .read()
        .unwrap()
        .iter()
        .filter(|r| r.enabled && !r.name.trim().is_empty() && host_matches(url, &r.host))
        .map(|r| (r.name.trim().to_string(), (r.action != "remove").then(|| r.value.clone())))
        .collect()
}

// ─────────────────────────────── tekrarla ───────────────────────────────

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepeatRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
    /// Geçersiz TLS sertifikasını kabul et (Burp gibi araya giren proxy'ler için).
    #[serde(default)]
    pub insecure: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepeatResponse {
    pub status: u16,
    pub status_text: String,
    pub version: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub body_truncated: bool,
    pub size: usize,
    pub elapsed_ms: u64,
}

const BODY_LIMIT: usize = 2 * 1024 * 1024;

/// İsteği alanın yerel SOCKS portundan gönderir: alan Tor'daysa Tor'dan, Burp'teyse Burp'ten geçer.
pub async fn repeat(proxy_port: u16, req: RepeatRequest) -> Result<RepeatResponse, String> {
    let client = reqwest::Client::builder()
        .proxy(reqwest::Proxy::all(format!("socks5h://127.0.0.1:{proxy_port}")).map_err(|e| e.to_string())?)
        .redirect(reqwest::redirect::Policy::none())
        .danger_accept_invalid_certs(req.insecure)
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;
    let method = reqwest::Method::from_bytes(req.method.trim().to_ascii_uppercase().as_bytes())
        .map_err(|_| "geçersiz yöntem")?;
    let mut rb = client.request(method, req.url.trim());
    for (k, v) in &req.headers {
        let k = k.trim();
        // Bağlantıya özgü başlıkları istemci kendisi yönetir.
        if k.is_empty() || k.eq_ignore_ascii_case("content-length") || k.eq_ignore_ascii_case("host") {
            continue;
        }
        rb = rb.header(k, v.trim());
    }
    if let Some(b) = req.body.filter(|b| !b.is_empty()) {
        rb = rb.body(b);
    }
    let start = Instant::now();
    let resp = rb.send().await.map_err(|e| {
        let mut s = e.to_string();
        let mut src = std::error::Error::source(&e);
        while let Some(inner) = src {
            s.push_str(": ");
            s.push_str(&inner.to_string());
            src = inner.source();
        }
        s
    })?;
    let status = resp.status();
    let version = format!("{:?}", resp.version());
    let headers = resp
        .headers()
        .iter()
        .map(|(k, v)| (k.to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned()))
        .collect();
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    let elapsed_ms = start.elapsed().as_millis() as u64;
    let truncated = bytes.len() > BODY_LIMIT;
    Ok(RepeatResponse {
        status: status.as_u16(),
        status_text: status.canonical_reason().unwrap_or("").to_string(),
        version,
        headers,
        body: String::from_utf8_lossy(&bytes[..bytes.len().min(BODY_LIMIT)]).into_owned(),
        body_truncated: truncated,
        size: bytes.len(),
        elapsed_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_host_matching() {
        assert!(host_matches("https://api.example.com/x", "example.com"));
        assert!(host_matches("https://example.com:8443/", "*.example.com"));
        assert!(!host_matches("https://evil-example.com/", "example.com"));
        assert!(host_matches("http://anything/", "*"));
    }

    #[test]
    fn changes_respect_enabled_and_action() {
        *RULES.write().unwrap() = vec![
            HeaderRule {
                enabled: true,
                host: "example.com".into(),
                action: "set".into(),
                name: "X-Test".into(),
                value: "1".into(),
            },
            HeaderRule {
                enabled: true,
                host: "*".into(),
                action: "remove".into(),
                name: "Referer".into(),
                value: String::new(),
            },
            HeaderRule {
                enabled: false,
                host: "*".into(),
                action: "set".into(),
                name: "X-Off".into(),
                value: "x".into(),
            },
        ];
        let c = changes_for("https://www.example.com/");
        assert_eq!(c, vec![("X-Test".to_string(), Some("1".to_string())), ("Referer".to_string(), None)]);
        assert_eq!(changes_for("https://other.org/").len(), 1);
        *RULES.write().unwrap() = vec![];
    }
}
