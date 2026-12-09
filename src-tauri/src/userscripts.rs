//! Kullanıcı betikleri ve stilleri: `<config>/scripts/*.user.js` ve `*.user.css`.
//!
//! Başlık biçimi (Tampermonkey ile uyumlu alt küme):
//! ```text
//! // ==UserScript==
//! // @name     Örnek
//! // @match    *://*.example.com/*
//! // @exclude  *://example.com/admin/*
//! // @run-at   document-start | document-end | document-idle
//! // @noframes
//! // ==/UserScript==
//! ```
//! CSS dosyalarında aynı satırlar `/* ... */` yorumunun içinde yazılır.
//!
//! Her etkin betik ayrı bir enjeksiyon olarak WebView2'ye "belge oluşturulunca çalıştır" diye verilir (birindeki
//! hata diğerlerini bozmaz). Kod doğrudan gömülür (eval yok), bu yüzden sayfanın CSP'si engellemez. Betikler sayfanın kendi
//! JavaScript dünyasında çalışır (Tampermonkey'deki `@grant none` gibi).

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserScript {
    pub file: String,
    pub name: String,
    /// js | css
    pub kind: String,
    pub matches: Vec<String>,
    pub excludes: Vec<String>,
    pub run_at: String,
    pub noframes: bool,
    pub enabled: bool,
    #[serde(skip)]
    pub code: String,
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    disabled: HashSet<String>,
}

static SCRIPTS: RwLock<Vec<UserScript>> = RwLock::new(Vec::new());
static DIR: RwLock<Option<PathBuf>> = RwLock::new(None);

fn state_file(dir: &Path) -> PathBuf {
    dir.join(".durum.json")
}

/// Başlıktan meta bilgileri okur.
pub fn parse(file: &str, text: &str) -> UserScript {
    let kind = if file.ends_with(".css") { "css" } else { "js" };
    let mut s = UserScript {
        file: file.to_string(),
        name: file.trim_end_matches(".user.js").trim_end_matches(".user.css").to_string(),
        kind: kind.into(),
        matches: vec![],
        excludes: vec![],
        run_at: if kind == "css" { "document-start".into() } else { "document-end".into() },
        noframes: false,
        enabled: true,
        code: text.to_string(),
    };
    for line in text.lines().take(80) {
        let l = line.trim().trim_start_matches("//").trim_start_matches("/*").trim_start_matches('*').trim();
        let Some(rest) = l.strip_prefix('@') else { continue };
        let (key, val) = rest
            .split_once(char::is_whitespace)
            .map(|(k, v)| (k, v.trim().trim_end_matches("*/").trim()))
            .unwrap_or((rest, ""));
        match key {
            "name" if !val.is_empty() => s.name = val.to_string(),
            "match" | "include" if !val.is_empty() => s.matches.push(val.to_string()),
            "exclude" | "exclude-match" if !val.is_empty() => s.excludes.push(val.to_string()),
            "run-at" if !val.is_empty() => s.run_at = val.to_string(),
            "noframes" => s.noframes = true,
            _ => {}
        }
    }
    if s.matches.is_empty() {
        s.matches.push("*://*/*".into());
    }
    s
}

pub fn load(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    *DIR.write().unwrap() = Some(dir.to_path_buf());
    let state: State =
        std::fs::read_to_string(state_file(dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut out: Vec<UserScript> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if !(name.ends_with(".user.js") || name.ends_with(".user.css")) {
                        return None;
                    }
                    let text = std::fs::read_to_string(e.path()).ok()?;
                    let mut s = parse(&name, &text);
                    s.enabled = !state.disabled.contains(&name);
                    Some(s)
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| a.file.cmp(&b.file));
    *SCRIPTS.write().unwrap() = out;
}

pub fn list() -> Vec<UserScript> {
    SCRIPTS.read().unwrap().clone()
}

pub fn dir() -> Option<PathBuf> {
    DIR.read().unwrap().clone()
}

pub fn set_enabled(file: &str, enabled: bool) -> Result<(), String> {
    let dir = dir().ok_or("betik klasörü yok")?;
    let mut state: State =
        std::fs::read_to_string(state_file(&dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if enabled {
        state.disabled.remove(file);
    } else {
        state.disabled.insert(file.to_string());
    }
    std::fs::write(state_file(&dir), serde_json::to_vec_pretty(&state).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    load(&dir);
    Ok(())
}

/// Bu site için şablon dosya oluşturur ve yolunu döndürür.
pub fn create(host: &str, kind: &str) -> Result<PathBuf, String> {
    let dir = dir().ok_or("betik klasörü yok")?;
    let safe: String =
        host.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '.' { c } else { '-' }).collect();
    let safe = if safe.is_empty() { "yeni".to_string() } else { safe };
    let pattern = if host.is_empty() { "*://*/*".to_string() } else { format!("*://*.{host}/*") };
    let (ext, body) = if kind == "css" {
        (
            "user.css",
            format!(
                "/* ==UserStyle==\n   @name   {safe} stili\n   @match  {pattern}\n   ==/UserStyle== */\n\nbody {{\n  /* stillerin */\n}}\n"
            ),
        )
    } else {
        (
            "user.js",
            format!(
                "// ==UserScript==\n// @name     {safe} betiği\n// @match    {pattern}\n// @run-at   document-end\n// ==/UserScript==\n\nconsole.log(\"Kuzgun betiği çalıştı:\", location.href);\n"
            ),
        )
    };
    let mut path = dir.join(format!("{safe}.{ext}"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{safe}-{n}.{ext}"));
        n += 1;
    }
    std::fs::write(&path, body).map_err(|e| e.to_string())?;
    load(&dir);
    Ok(path)
}

/// Desen → RegExp (src/lib/match.ts ile birebir aynı kurallar; ikisini birlikte değiştir).
const PRELUDE: &str = r#"var H=location.href,TOP=window.top===window;function E(x){return x.replace(/[.+?^${}()|[\]\\]/g,"\\$&").replace(/\*/g,".*")}function g(p){if(p==="<all_urls>")return /^(https?|wss?|file):/;var m=/^(\*|[a-z-]+):\/\/([^/]*)(\/.*)?$/i.exec(p);if(!m)return new RegExp("^"+E(p)+"$");var sc=m[1]==="*"?"(?:https?|wss?)":E(m[1]);var h=m[2]==="*"?"[^/]*":m[2].indexOf("*.")===0?"(?:[^/]*\\.)?"+E(m[2].slice(2)):E(m[2]);var pa=m[3]?E(m[3]):"/.*";return new RegExp("^"+sc+"://"+h+"(?::\\d+)?"+pa+"$")}function M(a){for(var i=0;i<a.length;i++){try{if(g(a[i]).test(H))return true}catch(e){}}return false}function A(f){var go=function(){if(document.documentElement)f();else requestAnimationFrame(go)};go()}"#;

/// Etkin her betik için ayrı bir enjeksiyon kodu: birindeki sözdizimi hatası diğerlerini etkilemez.
pub fn build_scripts() -> Vec<String> {
    let scripts = SCRIPTS.read().unwrap();
    scripts
        .iter()
        .filter(|s| s.enabled)
        .map(|s| {
            let m = serde_json::to_string(&s.matches).unwrap_or_default();
            let x = serde_json::to_string(&s.excludes).unwrap_or_default();
            let name = serde_json::to_string(&s.name).unwrap_or_default();
            let frames = if s.noframes { "TOP&&" } else { "" };
            let body = if s.kind == "css" {
                let css = serde_json::to_string(&s.code).unwrap_or_default();
                format!("A(function(){{var st=document.createElement('style');st.dataset.kuzgun={name};st.textContent={css};document.documentElement.appendChild(st)}});")
            } else {
                let run = format!("function(){{try{{
{}
}}catch(e){{console.error('[Kuzgun betiği: '+{name}+']',e)}}}}", s.code);
                match s.run_at.as_str() {
                    "document-start" => format!("({run})();"),
                    "document-idle" => format!(
                        "(function(f){{if(document.readyState==='complete')setTimeout(f,0);else addEventListener('load',function(){{setTimeout(f,0)}},{{once:true}})}})({run});"
                    ),
                    _ => format!(
                        "(function(f){{if(document.readyState!=='loading')f();else document.addEventListener('DOMContentLoaded',f,{{once:true}})}})({run});"
                    ),
                }
            };
            format!("(function(){{\"use strict\";{PRELUDE}if({frames}M({m})&&!M({x})){{{body}}}}})();")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_header() {
        let s = parse(
            "a.user.js",
            "// ==UserScript==\n// @name  Deneme Betiği\n// @match *://*.example.com/*\n// @exclude *://example.com/x/*\n// @run-at document-start\n// @noframes\n// ==/UserScript==\nalert(1)",
        );
        assert_eq!(s.name, "Deneme Betiği");
        assert_eq!(s.matches, vec!["*://*.example.com/*"]);
        assert_eq!(s.excludes, vec!["*://example.com/x/*"]);
        assert_eq!(s.run_at, "document-start");
        assert!(s.noframes);
        let c = parse(
            "b.user.css",
            "/* ==UserStyle==\n   @name Koyu\n   @match https://site.org/*\n   ==/UserStyle== */\nbody{}",
        );
        assert_eq!((c.kind.as_str(), c.name.as_str()), ("css", "Koyu"));
        assert_eq!(c.matches, vec!["https://site.org/*"]);
        assert_eq!(parse("c.user.js", "x()").matches, vec!["*://*/*"], "eşleşme yoksa her yer");
    }

    #[test]
    fn builds_one_injection_per_enabled_script() {
        *SCRIPTS.write().unwrap() = vec![
            UserScript { enabled: true, ..parse("a.user.js", "// @name A\nwindow.__a=1") },
            UserScript { enabled: false, ..parse("b.user.js", "// @name B\nwindow.__b=1") },
            UserScript { enabled: true, ..parse("c.user.css", "/* @name C */ body{color:red}") },
        ];
        let l = build_scripts();
        assert_eq!(l.len(), 2);
        assert!(l[0].contains("window.__a=1"));
        assert!(l.iter().all(|x| !x.contains("window.__b=1")));
        assert!(l[1].contains("color:red"));
        assert!(l[0].contains("function g(p)"), "desen fonksiyonu gömülü olmalı");
        *SCRIPTS.write().unwrap() = vec![];
        assert!(build_scripts().is_empty());
    }
}
