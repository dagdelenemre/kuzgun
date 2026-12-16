//! Linux geliştirici araçları. WebKitGTK'de Chrome DevTools protokolü (CDP) yok; araç panelinin kullandığı kısmı
//! WebKit'in kendi API'leriyle karşılanır ve aynı biçimde (CDP olay ve yanıtları) kabuğa verilir:
//!  * Ağ:        resource-load-started → Network.requestWillBeSent / responseReceived / loadingFinished / loadingFailed,
//!               Network.getResponseBody (WebResource verisi).
//!  * Sertifika: tls_info → Security.visibleSecurityStateChanged.
//!  * Depolama:  WebKit çerez yöneticisi (HttpOnly dahil) ve sayfanın erişemediği yalıtılmış bir JS dünyasında
//!               localStorage / sessionStorage.

use base64::Engine as _;
use gio::prelude::*;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use webkit2gtk::*;

use javascriptcore::ValueExt as _;

/// Yanıt gövdesi için akılda tutulan en fazla kaynak sayısı.
const MAX_RESOURCES: usize = 600;
/// Depolama işlemlerinin çalıştığı JS dünyası: sayfanın kendi betikleri buradaki nesnelere dokunamaz.
const WORLD: &str = "kuzgun-devtools";

pub struct DevTools {
    /// Araç paneli bu sekmeyi izliyor mu (Network/Security olayları yalnızca o zaman üretilir).
    subscribed: Cell<bool>,
    next: Cell<u64>,
    resources: RefCell<VecDeque<(String, WebResource)>>,
    start: Instant,
}

pub type Shared = Rc<DevTools>;

pub fn new() -> Shared {
    Rc::new(DevTools {
        subscribed: Cell::new(false),
        next: Cell::new(1),
        resources: RefCell::new(VecDeque::new()),
        start: Instant::now(),
    })
}

type Done = Box<dyn FnOnce(Result<String, String>) + Send>;

impl DevTools {
    fn ts(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    fn remember(&self, id: String, r: &WebResource) {
        let mut list = self.resources.borrow_mut();
        list.push_back((id, r.clone()));
        while list.len() > MAX_RESOURCES {
            list.pop_front();
        }
    }

    pub fn set_subscribed(&self, on: bool) {
        self.subscribed.set(on);
        if !on {
            self.resources.borrow_mut().clear();
        }
    }
}

fn emit(app: &AppHandle, tab: u64, event: &str, params: Value) {
    let _ = app.emit("cdp-event", json!({ "tab": tab, "event": event, "params": params.to_string() }));
}

fn headers(h: Option<soup::MessageHeaders>) -> Value {
    let mut m = serde_json::Map::new();
    if let Some(h) = h {
        h.foreach(|k, v| {
            // Aynı adlı başlıklar (Set-Cookie) CDP'deki gibi satır sonuyla birleşir.
            let e = m.entry(k.to_string()).or_insert_with(|| Value::String(String::new()));
            if let Value::String(s) = e {
                if !s.is_empty() {
                    s.push('\n');
                }
                s.push_str(v);
            }
        });
    }
    Value::Object(m)
}

/// Yanıtın türüne göre CDP kaynak tipi (Ağ panelindeki "Tür" sütunu).
fn kind_of(mime: &str, main: bool) -> &'static str {
    if main {
        return "Document";
    }
    let m = mime.to_ascii_lowercase();
    if m.contains("javascript") || m.contains("ecmascript") {
        "Script"
    } else if m.contains("css") {
        "Stylesheet"
    } else if m.starts_with("image/") {
        "Image"
    } else if m.starts_with("font/") || m.contains("font") {
        "Font"
    } else if m.starts_with("audio/") || m.starts_with("video/") {
        "Media"
    } else if m.contains("json") || m.contains("xml") {
        "Fetch"
    } else if m.contains("html") {
        "Document"
    } else {
        "Other"
    }
}

fn reason(status: u32) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        206 => "Partial Content",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "",
    }
}

fn response_json(r: &URIResponse) -> Value {
    let status = r.status_code();
    json!({
        "url": r.uri().map(|u| u.to_string()).unwrap_or_default(),
        "status": status,
        "statusText": reason(status),
        "mimeType": r.mime_type().map(|m| m.to_string()).unwrap_or_default(),
        "headers": headers(r.http_headers()),
    })
}

/// Sekmenin kaynak yüklemelerini izler (panel açık değilken hiçbir şey üretmez).
pub fn attach(web: &WebView, tab: u64, app: AppHandle, dt: Shared) {
    let app_sec = app.clone();
    let dt_sec = dt.clone();
    web.connect_load_changed(move |v, ev| {
        if ev == LoadEvent::Finished && dt_sec.subscribed.get() {
            emit_security(v, tab, &app_sec);
        }
    });

    web.connect_resource_load_started(move |v, res, req| {
        if !dt.subscribed.get() {
            return;
        }
        let id = dt.next.get();
        dt.next.set(id + 1);
        let rid = id.to_string();
        let main = v.main_resource().as_ref() == Some(res);
        emit(
            &app,
            tab,
            "Network.requestWillBeSent",
            json!({
                "requestId": rid,
                "timestamp": dt.ts(),
                "type": if main { "Document" } else { "Other" },
                "request": {
                    "url": req.uri().map(|u| u.to_string()).unwrap_or_default(),
                    "method": req.http_method().map(|m| m.to_string()).unwrap_or_else(|| "GET".into()),
                    "headers": headers(req.http_headers()),
                },
            }),
        );
        dt.remember(rid.clone(), res);

        // Yönlendirme: CDP'deki gibi aynı kimlikle yeni istek + önceki yanıt.
        let (a1, d1, r1) = (app.clone(), dt.clone(), rid.clone());
        // Not: webkit2gtk'nin connect_sent_request bağlaması, yönlendirme yokken NULL gelen yanıtı dolu sanıp programı
        // durdurur; sinyal genel yoldan bağlanır ve boş yanıt burada ele alınır.
        res.connect_local("sent-request", false, move |args| {
            let new_req = args.get(1).and_then(|v| v.get::<URIRequest>().ok())?;
            let redirect = args.get(2).and_then(|v| v.get::<Option<URIResponse>>().ok()).flatten()?;
            if redirect.status_code() == 0 {
                return None;
            }
            emit(
                &a1,
                tab,
                "Network.requestWillBeSent",
                json!({
                    "requestId": r1,
                    "timestamp": d1.ts(),
                    "type": if main { "Document" } else { "Other" },
                    "redirectResponse": response_json(&redirect),
                    "request": {
                        "url": new_req.uri().map(|u| u.to_string()).unwrap_or_default(),
                        "method": new_req.http_method().map(|m| m.to_string()).unwrap_or_else(|| "GET".into()),
                        "headers": headers(new_req.http_headers()),
                    },
                }),
            );
            None
        });

        let (a2, d2, r2) = (app.clone(), dt.clone(), rid.clone());
        res.connect_finished(move |r| {
            let Some(resp) = r.response() else { return };
            let mime = resp.mime_type().map(|m| m.to_string()).unwrap_or_default();
            let kind = kind_of(&mime, main);
            emit(
                &a2,
                tab,
                "Network.responseReceived",
                json!({ "requestId": r2, "timestamp": d2.ts(), "type": kind, "response": response_json(&resp) }),
            );
            let size = resp.content_length();
            emit(
                &a2,
                tab,
                "Network.loadingFinished",
                json!({ "requestId": r2, "timestamp": d2.ts(), "encodedDataLength": size }),
            );
        });

        let (a3, d3, r3) = (app.clone(), dt.clone(), rid);
        res.connect_failed(move |_, err| {
            let canceled = err.matches(gio::IOErrorEnum::Cancelled);
            emit(
                &a3,
                tab,
                "Network.loadingFailed",
                json!({ "requestId": r3, "timestamp": d3.ts(), "errorText": err.to_string(), "canceled": canceled }),
            );
        });
    });
}

/// Sayfanın TLS durumu ve sertifika zinciri (Sertifika paneli).
pub fn emit_security(v: &WebView, tab: u64, app: &AppHandle) {
    let uri = v.uri().map(|u| u.to_string()).unwrap_or_default();
    let state = if !uri.starts_with("https://") {
        json!({ "securityState": "insecure" })
    } else if let Some((cert, flags)) = v.tls_info() {
        let mut chain = vec![];
        let mut cur = Some(cert.clone());
        while let Some(c) = cur {
            if let Some(der) = c.certificate() {
                chain.push(base64::engine::general_purpose::STANDARD.encode(der.as_ref()));
            }
            cur = c.issuer();
            if chain.len() > 10 {
                break;
            }
        }
        let unix = |d: Option<glib::DateTime>| d.map(|d| d.to_unix());
        json!({
            "securityState": if flags.is_empty() { "secure" } else { "insecure" },
            "certificateSecurityState": {
                "certificate": chain,
                "subjectName": cert.subject_name().map(|s| s.to_string()),
                "issuer": cert.issuer_name().map(|s| s.to_string()),
                "validFrom": unix(cert.not_valid_before()),
                "validTo": unix(cert.not_valid_after()),
                "certificateNetworkError": if flags.is_empty() { Value::Null } else { Value::String(format!("{flags:?}")) },
            },
        })
    } else {
        json!({ "securityState": "unknown" })
    };
    emit(app, tab, "Security.visibleSecurityStateChanged", json!({ "visibleSecurityState": state }));
}

// ─────────────────────────────── CDP yöntemleri ───────────────────────────────

fn cookie_manager(v: &WebView) -> Option<CookieManager> {
    v.website_data_manager()?.cookie_manager()
}

fn cookie_json(c: &mut soup::Cookie) -> Value {
    let expires = c.expires().map(|d| d.to_unix());
    json!({
        "name": c.name().map(|s| s.to_string()).unwrap_or_default(),
        "value": c.value().map(|s| s.to_string()).unwrap_or_default(),
        "domain": c.domain().map(|s| s.to_string()).unwrap_or_default(),
        "path": c.path().map(|s| s.to_string()).unwrap_or_else(|| "/".into()),
        "expires": expires.map(|e| e as f64).unwrap_or(-1.0),
        "httpOnly": c.is_http_only(),
        "secure": c.is_secure(),
        "session": expires.is_none(),
        "sameSite": match c.same_site_policy() {
            soup::SameSitePolicy::Strict => "Strict",
            soup::SameSitePolicy::Lax => "Lax",
            _ => "None",
        },
    })
}

fn host_of(url: &str) -> Option<String> {
    glib::Uri::parse(url, glib::UriFlags::NONE).ok()?.host().map(|h| h.to_string())
}

fn str_param<'a>(p: &'a Value, k: &str) -> &'a str {
    p.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn cookie_from(p: &Value) -> Result<soup::Cookie, String> {
    let name = str_param(p, "name");
    if name.is_empty() {
        return Err("çerez adı yok".into());
    }
    let domain = match str_param(p, "domain") {
        "" => host_of(str_param(p, "url")).ok_or("çerez alanı yok")?,
        d => d.to_string(),
    };
    let path = match str_param(p, "path") {
        "" => "/",
        s => s,
    };
    let mut c = soup::Cookie::new(name, str_param(p, "value"), &domain, path, -1);
    c.set_secure(p.get("secure").and_then(Value::as_bool).unwrap_or(false));
    c.set_http_only(p.get("httpOnly").and_then(Value::as_bool).unwrap_or(false));
    c.set_same_site_policy(match str_param(p, "sameSite") {
        "Strict" => soup::SameSitePolicy::Strict,
        "Lax" => soup::SameSitePolicy::Lax,
        _ => soup::SameSitePolicy::None,
    });
    if let Some(e) = p.get("expires").and_then(Value::as_f64).filter(|e| *e > 0.0) {
        if let Ok(d) = glib::DateTime::from_unix_utc(e as i64) {
            c.set_expires(&d);
        }
    }
    Ok(c)
}

/// Sayfanın kökeni (localStorage / sessionStorage yalnızca açık sayfanın kökeninde düzenlenebilir).
fn origin_of(url: &str) -> Option<String> {
    let u = glib::Uri::parse(url, glib::UriFlags::NONE).ok()?;
    let scheme = u.scheme().to_string();
    let host = u.host()?.to_string();
    let port = u.port();
    let default = (scheme == "https" && port == 443) || (scheme == "http" && port == 80) || port <= 0;
    Some(if default { format!("{scheme}://{host}") } else { format!("{scheme}://{host}:{port}") })
}

fn eval(v: &WebView, js: String, done: Done) {
    v.evaluate_javascript(&js, Some(WORLD), None, None::<&gio::Cancellable>, move |r| {
        done(r.map(|val| val.to_str().to_string()).map_err(|e| e.to_string()));
    });
}

/// Araç panelinin CDP çağrısı. Sonuç JSON metni olarak döner.
pub fn call(v: &WebView, dt: &DevTools, method: &str, params: &str, done: Done) {
    let p: Value = serde_json::from_str(params).unwrap_or(Value::Null);
    match method {
        "Network.enable" | "Network.disable" | "Security.enable" | "Security.disable" | "DOMStorage.enable"
        | "DOMStorage.disable" | "Page.enable" => done(Ok("{}".into())),

        "Network.getResponseBody" => {
            let rid = str_param(&p, "requestId");
            let res = dt.resources.borrow().iter().find(|(id, _)| id == rid).map(|(_, r)| r.clone());
            let Some(res) = res else { return done(Err("yanıt artık bellekte değil".into())) };
            WebResourceExt::data(&res, None::<&gio::Cancellable>, move |r| {
                done(r.map_err(|e| e.to_string()).map(|bytes| {
                    match String::from_utf8(bytes) {
                        Ok(text) => json!({ "body": text, "base64Encoded": false }).to_string(),
                        Err(e) => json!({
                            "body": base64::engine::general_purpose::STANDARD.encode(e.into_bytes()),
                            "base64Encoded": true
                        })
                        .to_string(),
                    }
                }));
            });
        }

        "Network.getCookies" => {
            let url = p.get("urls").and_then(|u| u.get(0)).and_then(Value::as_str).unwrap_or_default().to_string();
            let url = if url.is_empty() { v.uri().map(|u| u.to_string()).unwrap_or_default() } else { url };
            let Some(cm) = cookie_manager(v) else { return done(Err("çerez yöneticisi yok".into())) };
            cm.cookies(&url, None::<&gio::Cancellable>, move |r| {
                done(r.map_err(|e| e.to_string()).map(|mut list| {
                    let cookies: Vec<Value> = list.iter_mut().map(cookie_json).collect();
                    json!({ "cookies": cookies }).to_string()
                }));
            });
        }

        "Network.setCookie" => {
            let Some(cm) = cookie_manager(v) else { return done(Err("çerez yöneticisi yok".into())) };
            match cookie_from(&p) {
                Ok(mut c) => cm.add_cookie(&mut c, None::<&gio::Cancellable>, move |r| {
                    done(r.map(|_| json!({ "success": true }).to_string()).map_err(|e| e.to_string()));
                }),
                Err(e) => done(Err(e)),
            }
        }

        "Network.deleteCookies" => {
            let Some(cm) = cookie_manager(v) else { return done(Err("çerez yöneticisi yok".into())) };
            match cookie_from(&p) {
                Ok(mut c) => cm.delete_cookie(&mut c, None::<&gio::Cancellable>, move |r| {
                    done(r.map(|_| "{}".to_string()).map_err(|e| e.to_string()));
                }),
                Err(e) => done(Err(e)),
            }
        }

        "DOMStorage.getDOMStorageItems" | "DOMStorage.setDOMStorageItem" | "DOMStorage.removeDOMStorageItem" => {
            let sid = p.get("storageId").cloned().unwrap_or(Value::Null);
            let want = sid.get("securityOrigin").and_then(Value::as_str).unwrap_or_default();
            let page = v.uri().map(|u| u.to_string()).unwrap_or_default();
            if origin_of(&page).as_deref() != Some(want) {
                return done(Err("depolama yalnızca açık sayfanın kökeninde düzenlenebilir".into()));
            }
            let store = if sid.get("isLocalStorage").and_then(Value::as_bool).unwrap_or(true) {
                "localStorage"
            } else {
                "sessionStorage"
            };
            let q = |k: &str| serde_json::to_string(str_param(&p, k)).unwrap_or_default();
            let js = match method {
                "DOMStorage.getDOMStorageItems" => {
                    format!("JSON.stringify({{entries: Object.keys({store}).map(k => [k, {store}.getItem(k)])}})")
                }
                "DOMStorage.setDOMStorageItem" => format!("{store}.setItem({}, {}); '{{}}'", q("key"), q("value")),
                _ => format!("{store}.removeItem({}); '{{}}'", q("key")),
            };
            eval(v, js, done);
        }

        _ => done(Err(format!("{method}: Linux sürümünde yok"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_types_follow_mime() {
        assert_eq!(kind_of("text/html", true), "Document");
        assert_eq!(kind_of("application/javascript", false), "Script");
        assert_eq!(kind_of("text/css", false), "Stylesheet");
        assert_eq!(kind_of("image/png", false), "Image");
        assert_eq!(kind_of("application/json", false), "Fetch");
        assert_eq!(kind_of("application/octet-stream", false), "Other");
    }

    #[test]
    fn origins_drop_default_ports() {
        assert_eq!(origin_of("https://example.com/a?b").as_deref(), Some("https://example.com"));
        assert_eq!(origin_of("http://localhost:8080/").as_deref(), Some("http://localhost:8080"));
        assert_eq!(origin_of("https://example.com:443/").as_deref(), Some("https://example.com"));
    }
}
