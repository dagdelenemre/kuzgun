//! Tor modunda kimliği ele veren tarayıcı değerlerini Tor Browser'daki gibi sabitler:
//! saat dilimi UTC, dil en-US, işlemci çekirdeği 4, tarayıcı kimliğinde "WebView2" izi yok (sıradan Edge görünür).
//! Değerler sekme başına DevTools protokolüyle uygulanır; alan Tor'dan çıkınca geri alınır.

use serde_json::json;

/// Chromium ağırlıkları (q=…) kendisi ekler: sonuç standart Chrome başlığı "en-US,en;q=0.9" olur,
/// navigator.languages da ["en-US", "en"].
pub const ACCEPT_LANGUAGE: &str = "en-US,en";

/// (CDP yöntemi, parametreler) listesi. `on` false ise geçersiz kılmaları kaldırır.
pub fn commands(on: bool, user_agent: &str, real_cores: usize) -> Vec<(&'static str, String)> {
    if !on {
        return vec![
            ("Emulation.setTimezoneOverride", json!({ "timezoneId": "" }).to_string()),
            ("Emulation.setLocaleOverride", json!({}).to_string()),
            (
                "Emulation.setHardwareConcurrencyOverride",
                json!({ "hardwareConcurrency": real_cores.max(1) }).to_string(),
            ),
            ("Emulation.setUserAgentOverride", json!({ "userAgent": "" }).to_string()),
        ];
    }
    let full =
        user_agent.split("Chrome/").nth(1).and_then(|r| r.split_whitespace().next()).unwrap_or("0.0.0.0").to_string();
    let major = full.split('.').next().unwrap_or("0").to_string();
    let brands = json!([
        { "brand": "Microsoft Edge", "version": major },
        { "brand": "Chromium", "version": major },
        { "brand": "Not.A/Brand", "version": "24" },
    ]);
    let full_list = json!([
        { "brand": "Microsoft Edge", "version": full },
        { "brand": "Chromium", "version": full },
        { "brand": "Not.A/Brand", "version": "24.0.0.0" },
    ]);
    vec![
        ("Emulation.setTimezoneOverride", json!({ "timezoneId": "UTC" }).to_string()),
        ("Emulation.setLocaleOverride", json!({ "locale": "en-US" }).to_string()),
        ("Emulation.setHardwareConcurrencyOverride", json!({ "hardwareConcurrency": 4 }).to_string()),
        (
            "Emulation.setUserAgentOverride",
            json!({
                "userAgent": user_agent,
                "acceptLanguage": ACCEPT_LANGUAGE,
                "platform": "Win32",
                "userAgentMetadata": {
                    "brands": brands,
                    "fullVersionList": full_list,
                    "fullVersion": full,
                    "platform": "Windows",
                    "platformVersion": "10.0.0",
                    "architecture": "x86",
                    "model": "",
                    "mobile": false,
                    "bitness": "64",
                    "wow64": false,
                },
            })
            .to_string(),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tor_overrides_hide_locale_timezone_and_webview2() {
        let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Safari/537.36 Edg/158.0.0.0";
        let c = commands(true, ua, 12);
        let all = c.iter().map(|(m, p)| format!("{m} {p}")).collect::<Vec<_>>().join("\n");
        assert!(all.contains(r#""timezoneId":"UTC""#));
        assert!(all.contains(r#""locale":"en-US""#));
        assert!(all.contains(r#""hardwareConcurrency":4"#));
        assert!(all.contains(ACCEPT_LANGUAGE));
        assert!(all.contains(r#""version":"158""#));
        assert!(!all.contains("WebView2"), "WebView2 markası görünmemeli");
        let off = commands(false, ua, 12);
        assert!(off.iter().any(|(m, p)| *m == "Emulation.setTimezoneOverride" && p.contains(r#""timezoneId":"""#)));
        assert!(off.iter().any(|(_, p)| p.contains(r#""hardwareConcurrency":12"#)));
    }
}
