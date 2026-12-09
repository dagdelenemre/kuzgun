//! Kısayol eşleme. İçerik sayfası odaktayken WebView2'nin AcceleratorKeyPressed olayı
//! buradan geçer; eşleşen eylem kabuğa "action" olayıyla iletilir.
//! Ad kuralları src/lib/keys.ts ile birebir aynıdır.

use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

static KEYMAP: LazyLock<RwLock<HashMap<String, String>>> = LazyLock::new(Default::default);

const MODS: [&str; 4] = ["ctrl", "alt", "shift", "meta"];

pub fn normalize(combo: &str) -> String {
    let parts: Vec<String> = combo
        .to_lowercase()
        .split('+')
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .map(|p| {
            match p {
                "control" => "ctrl",
                "cmd" | "win" | "super" => "meta",
                "option" => "alt",
                "escape" => "esc",
                "plus" => "=",
                o => o,
            }
            .to_string()
        })
        .collect();
    let mut out: Vec<String> = MODS.iter().filter(|m| parts.iter().any(|p| p == *m)).map(|m| m.to_string()).collect();
    out.extend(parts.into_iter().filter(|p| !MODS.contains(&p.as_str())));
    out.join("+")
}

pub fn set_bindings<'a>(bindings: impl IntoIterator<Item = (&'a String, &'a String)>) {
    let map = bindings.into_iter().map(|(k, v)| (normalize(k), v.clone())).collect();
    *KEYMAP.write().unwrap() = map;
}

pub fn lookup(combo: &str) -> Option<String> {
    KEYMAP.read().unwrap().get(combo).cloned()
}

pub fn vk_name(vk: u32) -> Option<String> {
    Some(match vk {
        0x41..=0x5A => ((vk as u8) as char).to_ascii_lowercase().to_string(),
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x60..=0x69 => ((b'0' + (vk - 0x60) as u8) as char).to_string(),
        0x70..=0x87 => format!("f{}", vk - 0x6F),
        0x25 => "left".into(),
        0x26 => "up".into(),
        0x27 => "right".into(),
        0x28 => "down".into(),
        0x09 => "tab".into(),
        0x0D => "enter".into(),
        0x1B => "esc".into(),
        0x20 => "space".into(),
        0x08 => "backspace".into(),
        0x2E => "delete".into(),
        0x24 => "home".into(),
        0x23 => "end".into(),
        0x21 => "pageup".into(),
        0x22 => "pagedown".into(),
        0xBC => ",".into(),
        0xBE => ".".into(),
        0xBD | 0x6D => "-".into(),
        0xBB | 0x6B => "=".into(),
        0xBF => "/".into(),
        0xBA => ";".into(),
        0xDB => "[".into(),
        0xDD => "]".into(),
        0xDC => "\\".into(),
        0xDE => "'".into(),
        0xC0 => "`".into(),
        _ => return None,
    })
}

pub fn combo(ctrl: bool, alt: bool, shift: bool, meta: bool, vk: u32) -> Option<String> {
    let key = vk_name(vk)?;
    let mut parts = Vec::with_capacity(5);
    if ctrl {
        parts.push("ctrl".to_string());
    }
    if alt {
        parts.push("alt".to_string());
    }
    if shift {
        parts.push("shift".to_string());
    }
    if meta {
        parts.push("meta".to_string());
    }
    parts.push(key);
    Some(parts.join("+"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes() {
        assert_eq!(normalize("Shift+Ctrl+T"), "ctrl+shift+t");
        assert_eq!(normalize("ctrl + alt + 1"), "ctrl+alt+1");
        assert_eq!(normalize("Control+Plus"), "ctrl+=");
    }

    #[test]
    fn vk_combos() {
        assert_eq!(combo(true, false, false, false, 0x54).as_deref(), Some("ctrl+t"));
        assert_eq!(combo(true, false, true, false, 0x09).as_deref(), Some("ctrl+shift+tab"));
        assert_eq!(combo(false, false, false, false, 0x74).as_deref(), Some("f5"));
        assert_eq!(combo(true, false, false, false, 0xBC).as_deref(), Some("ctrl+,"));
    }
}
