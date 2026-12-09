//! Kuzgun modülleri (JS eklenti API'si): `<config>/plugins/<ad>/plugin.js`.
//!
//! Modüller kabuğun içinde çalışır ve kabuğun tüm yetkilerine sahiptir (sekmeler, CDP, ayarlar).
//! Bu yüzden yalnızca config.toml'da `[plugins] enabled` listesine adı yazılmış modüller yüklenir.
//! API belgesi: docs/MODULLER.md

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    pub name: String,
    pub description: String,
    pub enabled: bool,
}

pub fn safe_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn entry(dir: &Path, name: &str) -> PathBuf {
    dir.join(name).join("plugin.js")
}

/// İlk yorum satırındaki "@description" ya da ilk yorum satırı.
fn describe(code: &str) -> String {
    for l in code.lines().take(20) {
        let l = l.trim().trim_start_matches("//").trim_start_matches("/*").trim_start_matches('*').trim();
        if let Some(d) = l.strip_prefix("@description") {
            return d.trim().to_string();
        }
    }
    code.lines().next().unwrap_or("").trim().trim_start_matches("//").trim().to_string()
}

pub fn list(dir: &Path, enabled: &[String]) -> Vec<PluginInfo> {
    let mut out: Vec<PluginInfo> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if !safe_name(&name) {
                        return None;
                    }
                    let code = std::fs::read_to_string(entry(dir, &name)).ok()?;
                    Some(PluginInfo { description: describe(&code), enabled: enabled.contains(&name), name })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Etkin modülün kaynağı. Etkin değilse ya da ad geçersizse hata.
pub fn code(dir: &Path, name: &str, enabled: &[String]) -> Result<String, String> {
    if !safe_name(name) {
        return Err("geçersiz modül adı".into());
    }
    if !enabled.iter().any(|e| e == name) {
        return Err(format!("{name} etkin değil"));
    }
    std::fs::read_to_string(entry(dir, name)).map_err(|e| format!("{name}: {e}"))
}

pub const EXAMPLE: &str = include_str!("example_plugin.js");

/// Örnek modülü (yoksa) yazar.
pub fn write_example(dir: &Path) -> std::io::Result<PathBuf> {
    let d = dir.join("ornek-modul");
    std::fs::create_dir_all(&d)?;
    let f = d.join("plugin.js");
    if !f.exists() {
        std::fs::write(&f, EXAMPLE)?;
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_enabled_and_safe_names_load() {
        let dir = std::env::temp_dir().join(format!("kuzgun-plug-{}", std::process::id()));
        write_example(&dir).unwrap();
        let l = list(&dir, &[]);
        assert_eq!(l.len(), 1);
        assert!(!l[0].enabled);
        assert!(!l[0].description.is_empty());
        assert!(code(&dir, "ornek-modul", &[]).is_err(), "etkin değilse kod verilmemeli");
        assert!(code(&dir, "ornek-modul", &["ornek-modul".into()]).unwrap().contains("activate"));
        assert!(code(&dir, "../etc", &["../etc".into()]).is_err(), "yol geçişi reddedilmeli");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
