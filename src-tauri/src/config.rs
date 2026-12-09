//! Ayarlar: config.toml (kullanıcı) varsayılanların üstüne derinlemesine birleştirilir.
//! Dosya değişince yeniden yüklenir ve kabuğa "config-changed" olayı gönderilir.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const DEFAULT_TOML: &str = include_str!("default_config.toml");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub general: General,
    pub search: Search,
    pub appearance: Appearance,
    pub layout: Layout,
    pub performance: Performance,
    pub newtab: NewTab,
    pub network: Network,
    pub privacy: Privacy,
    pub extensions: Extensions,
    pub plugins: Plugins,
    pub updates: Updates,
    pub keybindings: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Network {
    pub default_mode: String,
    /// Doğrudan modda yerel proxy'yi atla (hızlı; DNS sistemden çözülür).
    pub fast_direct: bool,
    pub doh: bool,
    pub doh_servers: Vec<String>,
    pub antidpi_method: String,
    pub upstream_proxy: String,
    pub wireguard_config: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plugins {
    /// Yüklenecek modüllerin adları (<config>/plugins/<ad>/plugin.js). Tam yetkiyle çalışırlar.
    pub enabled: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Extensions {
    /// Paketlenmemiş Chrome eklentisi klasörleri (manifest.json içeren).
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Privacy {
    pub adblock: bool,
    pub adblock_lists: Vec<String>,
    pub adblock_allowlist: Vec<String>,
    pub tracking_prevention: String,
    pub fingerprint_noise: bool,
    pub block_webrtc_leak: bool,
    pub encrypt_data: bool,
    pub history_days: u32,
}

impl Config {
    pub fn net_config(&self) -> crate::net::NetConfig {
        crate::net::NetConfig {
            doh: self.network.doh,
            doh_servers: self.network.doh_servers.clone(),
            antidpi: crate::net::antidpi::Method::parse(&self.network.antidpi_method),
            upstream_proxy: self.network.upstream_proxy.clone(),
            wireguard_config: self.network.wireguard_config.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct General {
    pub language: String,
    pub search_engine: String,
    pub homepage: String,
    pub restore_session: bool,
    /// Kuzgun varsayılan tarayıcı değilse açılışta sor.
    pub ask_default_browser: bool,
    pub save_passwords: bool,
    pub autofill: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Updates {
    /// Açılışta yeni sürümü denetle (yalnızca bildirir; kurulum kullanıcı onayıyla).
    pub auto_check: bool,
    /// latest.json adresi (https). Boşsa güncelleme denetlenmez.
    pub endpoint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Search {
    /// Tor modundaki alanlarda kullanılan arama motoru (varsayılan: DuckDuckGo .onion).
    pub tor_engine: String,
    pub shortcuts: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Appearance {
    pub theme: String,
    pub backdrop: String,
    pub accent: String,
    pub radius: f64,
    pub content_radius: f64,
    pub font_family: String,
    pub font_size: f64,
    pub density: String,
    pub animations: bool,
    pub custom_css: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layout {
    pub tabs: String,
    pub sidebar_position: String,
    pub sidebar_width: f64,
    pub content_margin: f64,
    pub show_nav_buttons: bool,
    pub show_address_bar: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Performance {
    pub suspend_after_secs: u64,
    pub discard_after_secs: u64,
    pub low_memory_background: bool,
    pub keep_audible_awake: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewTab {
    pub show_clock: bool,
    pub shortcuts: Vec<Shortcut>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shortcut {
    pub name: String,
    pub url: String,
}

impl Default for Config {
    fn default() -> Self {
        toml::from_str(DEFAULT_TOML).expect("varsayılan config geçerli olmalı")
    }
}

fn merge(base: &mut toml::Table, over: toml::Table) {
    for (k, v) in over {
        match (base.get_mut(&k), v) {
            (Some(toml::Value::Table(b)), toml::Value::Table(o)) => merge(b, o),
            (_, v) => {
                base.insert(k, v);
            }
        }
    }
}

/// Kullanıcı metnini varsayılanların üstüne birleştirip doğrular.
pub fn parse(user: &str) -> Result<Config, String> {
    let mut base: toml::Table = toml::from_str(DEFAULT_TOML).map_err(|e| e.to_string())?;
    let over: toml::Table = toml::from_str(user).map_err(|e| e.to_string())?;
    merge(&mut base, over);
    let mut cfg: Config = toml::Value::Table(base).try_into().map_err(|e: toml::de::Error| e.to_string())?;
    cfg.keybindings.retain(|_, v| !v.trim().is_empty());
    cfg.appearance.radius = cfg.appearance.radius.clamp(0.0, 32.0);
    cfg.appearance.content_radius = cfg.appearance.content_radius.clamp(0.0, 32.0);
    cfg.layout.sidebar_width = cfg.layout.sidebar_width.clamp(160.0, 600.0);
    cfg.layout.content_margin = cfg.layout.content_margin.clamp(0.0, 40.0);
    Ok(cfg)
}

pub struct Paths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
}

impl Paths {
    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }
    pub fn themes_dir(&self) -> PathBuf {
        self.config_dir.join("themes")
    }
    pub fn scripts_dir(&self) -> PathBuf {
        self.config_dir.join("scripts")
    }
    pub fn plugins_dir(&self) -> PathBuf {
        self.config_dir.join("plugins")
    }
    pub fn session_file(&self) -> PathBuf {
        self.data_dir.join("session.json")
    }
    pub fn adblock_dir(&self) -> PathBuf {
        self.data_dir.join("adblock")
    }
    pub fn workspace_dir(&self, id: &str) -> PathBuf {
        // Kimlik dosya yolu olarak güvenli olsun.
        let safe: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
        self.data_dir.join("workspaces").join(safe)
    }
}

/// config.toml'u okur; yoksa açıklamalı varsayılan dosyayı yazar.
pub fn load(paths: &Paths) -> (Config, Option<String>) {
    let file = paths.config_file();
    let _ = std::fs::create_dir_all(&paths.config_dir);
    let _ = std::fs::create_dir_all(paths.themes_dir());
    if !file.exists() {
        let _ = std::fs::write(&file, DEFAULT_TOML);
        write_example_theme(&paths.themes_dir());
    }
    match std::fs::read_to_string(&file) {
        Ok(text) => match parse(&text) {
            Ok(c) => (c, None),
            Err(e) => (Config::default(), Some(e)),
        },
        Err(e) => (Config::default(), Some(e.to_string())),
    }
}

fn write_example_theme(dir: &Path) {
    let example = r#"/*
 * Örnek kullanıcı teması. Kullanmak için config.toml'da: theme = "ornek"
 * Tüm değişkenler: docs/TEMALAR.md
 */
:root {
  --k-accent: #ff6b9d !important;
  --k-bg: #1a1420;
  --k-bg-translucent: rgba(40, 18, 38, 0.45);
  --k-text: #f6e9f2;
  --k-text-dim: #b39aae;
  --k-tab-active: rgba(255, 107, 157, 0.16);
  --k-content-bg: #1f1824;
  --k-popup: rgba(36, 24, 40, 0.97);
}
"#;
    let _ = std::fs::write(dir.join("ornek.css"), example);
}

/// "layout.tabs" gibi bir yola değer yazar; yorumları ve biçimi korur.
pub fn set_value(file: &Path, path: &str, value: &serde_json::Value) -> Result<(), String> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
    let parts: Vec<&str> = path.split('.').collect();
    let (last, tables) = parts.split_last().ok_or("boş yol")?;

    let mut item = doc.as_item_mut();
    for p in tables {
        if item.get(p).is_none() {
            item[p] = toml_edit::table();
        }
        item = &mut item[p];
    }
    let v: toml_edit::Value = match value {
        serde_json::Value::Bool(b) => (*b).into(),
        serde_json::Value::Number(n) if n.is_i64() => n.as_i64().unwrap().into(),
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0).into(),
        serde_json::Value::String(s) => s.as_str().into(),
        serde_json::Value::Array(items) => {
            let mut arr = toml_edit::Array::new();
            for it in items {
                match it {
                    serde_json::Value::String(s) => arr.push(s.as_str()),
                    other => return Err(format!("dizide yalnızca metin olabilir: {other}")),
                }
            }
            toml_edit::Value::Array(arr)
        }
        other => return Err(format!("desteklenmeyen değer: {other}")),
    };
    item[*last] = toml_edit::value(v);

    // Geçersiz bir şey yazmayalım.
    parse(&doc.to_string())?;
    std::fs::write(file, doc.to_string()).map_err(|e| e.to_string())
}

/// Kısayol atar: `combo` → `action`. `old` verilirse o kısayol kaldırılır ("" yazılır, varsayılanı da ezer).
pub fn set_keybinding(file: &Path, combo: &str, action: &str, old: Option<&str>) -> Result<(), String> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
    if doc.get("keybindings").is_none() {
        doc["keybindings"] = toml_edit::table();
    }
    let tbl = doc["keybindings"].as_table_mut().ok_or("keybindings tablo değil")?;
    if let Some(o) = old.filter(|o| !o.is_empty() && *o != combo) {
        tbl[o] = toml_edit::value("");
    }
    tbl[combo] = toml_edit::value(action);
    parse(&doc.to_string())?;
    std::fs::write(file, doc.to_string()).map_err(|e| e.to_string())
}

/// Bir dizi ayarına değer ekler ya da (varsa) çıkarır. Değer artık listedeyse `true` döner.
pub fn toggle_list_value(file: &Path, path: &str, value: &str) -> Result<bool, String> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
    let parts: Vec<&str> = path.split('.').collect();
    let (last, tables) = parts.split_last().ok_or("boş yol")?;
    let mut item = doc.as_item_mut();
    for p in tables {
        if item.get(p).is_none() {
            item[p] = toml_edit::table();
        }
        item = &mut item[p];
    }
    if item.get(last).and_then(|i| i.as_array()).is_none() {
        // Kullanıcı dosyasında yoksa varsayılan listeyle başla.
        let defaults: Vec<String> = Config::default().privacy.adblock_allowlist;
        let mut arr = toml_edit::Array::new();
        for d in defaults {
            arr.push(d);
        }
        item[*last] = toml_edit::value(arr);
    }
    let arr = item[*last].as_array_mut().ok_or("dizi değil")?;
    let pos = arr.iter().position(|v| v.as_str() == Some(value));
    let now_in = match pos {
        Some(i) => {
            arr.remove(i);
            false
        }
        None => {
            arr.push(value);
            true
        }
    };
    parse(&doc.to_string())?;
    std::fs::write(file, doc.to_string()).map_err(|e| e.to_string())?;
    Ok(now_in)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let c = Config::default();
        assert_eq!(c.layout.tabs, "vertical");
        assert!(c.keybindings.contains_key("ctrl+t"));
    }

    #[test]
    fn user_overrides_merge() {
        let c = parse("[layout]\ntabs = \"horizontal\"\n[keybindings]\n\"ctrl+t\" = \"\"\n\"ctrl+j\" = \"tab.new\"")
            .unwrap();
        assert_eq!(c.layout.tabs, "horizontal");
        assert_eq!(c.layout.sidebar_position, "left");
        assert!(!c.keybindings.contains_key("ctrl+t"));
        assert_eq!(c.keybindings.get("ctrl+j").map(String::as_str), Some("tab.new"));
        assert!(c.keybindings.contains_key("ctrl+w"));
    }

    #[test]
    fn toggles_list_values() {
        let f = std::env::temp_dir().join(format!("kuzgun-cfg-{}.toml", std::process::id()));
        std::fs::write(&f, "# yorum\n[general]\nlanguage = \"tr\"\n").unwrap();
        assert!(toggle_list_value(&f, "privacy.adblock_allowlist", "example.com").unwrap());
        let c = parse(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(c.privacy.adblock_allowlist, vec!["example.com"]);
        assert!(!toggle_list_value(&f, "privacy.adblock_allowlist", "example.com").unwrap());
        assert!(std::fs::read_to_string(&f).unwrap().contains("# yorum"));
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn sets_arrays_and_keybindings() {
        let f = std::env::temp_dir().join(format!("kuzgun-cfg2-{}.toml", std::process::id()));
        std::fs::write(&f, "").unwrap();
        set_value(&f, "network.doh_servers", &serde_json::json!(["https://a/dns-query"])).unwrap();
        set_keybinding(&f, "ctrl+.", "palette.open", Some("ctrl+k")).unwrap();
        let c = parse(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(c.network.doh_servers, vec!["https://a/dns-query"]);
        assert_eq!(c.keybindings.get("ctrl+.").map(String::as_str), Some("palette.open"));
        assert!(!c.keybindings.contains_key("ctrl+k"), "eski kısayol kaldırılmalı");
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn bad_toml_is_error() {
        assert!(parse("[layout\n").is_err());
        assert!(parse("[layout]\ntabs = 5").is_err());
    }
}
