//! Paketlenmemiş Chrome eklentileri (WebView2 BrowserExtension API).
//!
//! Eklenti klasörleri config.toml'da `[extensions] paths` listesinde durur. Her çalışma alanı ayrı bir profil
//! olduğundan eklentiler alanın ilk sayfası açıldığında o profile kurulur. Klasör → eklenti kimliği eşlemesi
//! `extensions.json`'da tutulur; listeden çıkarılan klasörün eklentisi profillerden kaldırılır.
//!
//! Sınır: WebView2 eklenti araç çubuğu göstermez. Açılır pencere / seçenekler sayfası manifest'ten okunup
//! sekmede açılabilir.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtInfo {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub path: Option<String>,
    /// Sekmede açılabilecek sayfa (açılır pencere ya da seçenekler).
    pub page: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Mapping {
    /// klasör → eklenti kimliği
    ids: HashMap<String, String>,
}

static MAP: RwLock<Option<(PathBuf, Mapping)>> = RwLock::new(None);

pub fn load(file: &Path) {
    let m: Mapping = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    *MAP.write().unwrap() = Some((file.to_path_buf(), m));
}

fn save() {
    if let Some((file, m)) = MAP.read().unwrap().as_ref() {
        if let Ok(json) = serde_json::to_vec_pretty(m) {
            let _ = crate::crypto::write_atomic(file, &json);
        }
    }
}

pub fn remember(path: &str, id: &str) {
    if let Some((_, m)) = MAP.write().unwrap().as_mut() {
        m.ids.insert(norm(path), id.to_string());
    }
    save();
}

pub fn id_of(path: &str) -> Option<String> {
    MAP.read().unwrap().as_ref().and_then(|(_, m)| m.ids.get(&norm(path)).cloned())
}

pub fn path_of(id: &str) -> Option<String> {
    MAP.read().unwrap().as_ref().and_then(|(_, m)| m.ids.iter().find(|(_, v)| *v == id).map(|(k, _)| k.clone()))
}

pub fn forget(path: &str) {
    if let Some((_, m)) = MAP.write().unwrap().as_mut() {
        m.ids.remove(&norm(path));
    }
    save();
}

fn norm(p: &str) -> String {
    p.trim().trim_end_matches(['\\', '/']).replace('/', "\\").to_lowercase()
}

/// Klasörün geçerli bir eklenti olup olmadığını denetler ve adını döndürür.
pub fn validate(path: &str) -> Result<String, String> {
    let manifest = Path::new(path.trim()).join("manifest.json");
    let text = std::fs::read_to_string(&manifest).map_err(|_| format!("{}: manifest.json bulunamadı", path.trim()))?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("manifest.json okunamadı: {e}"))?;
    Ok(v.get("name").and_then(|n| n.as_str()).unwrap_or("?").to_string())
}

/// Manifest'ten sekmede açılabilecek sayfa: açılır pencere > seçenekler.
pub fn page_of(path: &str) -> Option<String> {
    let text = std::fs::read_to_string(Path::new(path).join("manifest.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    [
        v.pointer("/action/default_popup"),
        v.pointer("/browser_action/default_popup"),
        v.pointer("/options_ui/page"),
        v.get("options_page"),
    ]
    .into_iter()
    .flatten()
    .find_map(|p| p.as_str().map(|s| s.trim_start_matches('/').to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_page_and_validation() {
        let dir = std::env::temp_dir().join(format!("kuzgun-ext-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("manifest.json"), r#"{"name":"Deneme","manifest_version":3,"action":{"default_popup":"/popup.html"},"options_page":"opt.html"}"#).unwrap();
        let p = dir.to_string_lossy().to_string();
        assert_eq!(validate(&p).unwrap(), "Deneme");
        assert_eq!(page_of(&p).as_deref(), Some("popup.html"));
        assert!(validate("C:\\yok\\boyle-bir-klasor").is_err());
        assert_eq!(norm("C:/A/b/"), "c:\\a\\b");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
