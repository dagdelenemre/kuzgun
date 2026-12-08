//! Geçmiş ve yer imleri (SQLite) + Brave'den içe aktarma.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct Store(pub Mutex<Connection>);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub visit_count: i64,
    pub last_visit: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub folder: String,
    pub created: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub url: String,
    pub title: String,
    pub kind: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub profile: String,
    pub bookmarks: usize,
    pub history: usize,
    pub warnings: Vec<String>,
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Kaydedilmeye değer bir adres mi? (iç sayfalar, about:, data: vb. hariç)
pub fn recordable(url: &str) -> bool {
    (url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file://")) && url.len() < 4096
}

fn like_pattern(q: &str) -> String {
    let esc = q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
    format!("%{esc}%")
}

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA synchronous=NORMAL;
         PRAGMA foreign_keys=ON;
         CREATE TABLE IF NOT EXISTS history(
            id INTEGER PRIMARY KEY,
            url TEXT NOT NULL UNIQUE,
            title TEXT NOT NULL DEFAULT '',
            visit_count INTEGER NOT NULL DEFAULT 0,
            last_visit INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS history_last ON history(last_visit DESC);
         CREATE TABLE IF NOT EXISTS bookmarks(
            id INTEGER PRIMARY KEY,
            url TEXT NOT NULL,
            title TEXT NOT NULL DEFAULT '',
            folder TEXT NOT NULL DEFAULT '',
            created INTEGER NOT NULL
         );
         CREATE UNIQUE INDEX IF NOT EXISTS bookmarks_url ON bookmarks(url, folder);",
    )?;
    Ok(conn)
}

impl Store {
    pub fn new(conn: Connection) -> Self {
        Store(Mutex::new(conn))
    }

    fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    // ───────────── geçmiş ─────────────

    pub fn record_visit(&self, url: &str, title: &str) {
        if !recordable(url) {
            return;
        }
        let _ = self.db().execute(
            "INSERT INTO history(url, title, visit_count, last_visit) VALUES (?1, ?2, 1, ?3)
             ON CONFLICT(url) DO UPDATE SET visit_count = visit_count + 1, last_visit = excluded.last_visit,
               title = CASE WHEN excluded.title <> '' THEN excluded.title ELSE history.title END",
            params![url, title, now_ms()],
        );
    }

    pub fn update_title(&self, url: &str, title: &str) {
        if !recordable(url) || title.is_empty() {
            return;
        }
        let _ = self.db().execute("UPDATE history SET title = ?2 WHERE url = ?1", params![url, title]);
    }

    pub fn history(&self, query: &str, offset: i64, limit: i64) -> rusqlite::Result<Vec<HistoryEntry>> {
        let db = self.db();
        let mut st = db.prepare(
            "SELECT id, url, title, visit_count, last_visit FROM history
             WHERE ?1 = '' OR url LIKE ?2 ESCAPE '\\' OR title LIKE ?2 ESCAPE '\\'
             ORDER BY last_visit DESC LIMIT ?3 OFFSET ?4",
        )?;
        st.query_map(params![query, like_pattern(query), limit, offset], |r| {
            Ok(HistoryEntry {
                id: r.get(0)?,
                url: r.get(1)?,
                title: r.get(2)?,
                visit_count: r.get(3)?,
                last_visit: r.get(4)?,
            })
        })?
        .collect()
    }

    pub fn history_delete(&self, id: i64) -> rusqlite::Result<()> {
        self.db().execute("DELETE FROM history WHERE id = ?1", [id]).map(|_| ())
    }

    pub fn history_clear(&self) -> rusqlite::Result<()> {
        self.db().execute_batch("DELETE FROM history; VACUUM;")
    }

    // ───────────── yer imleri ─────────────

    pub fn bookmarks(&self, query: &str) -> rusqlite::Result<Vec<Bookmark>> {
        let db = self.db();
        let mut st = db.prepare(
            "SELECT id, url, title, folder, created FROM bookmarks
             WHERE ?1 = '' OR url LIKE ?2 ESCAPE '\\' OR title LIKE ?2 ESCAPE '\\' OR folder LIKE ?2 ESCAPE '\\'
             ORDER BY folder, created",
        )?;
        st.query_map(params![query, like_pattern(query)], |r| {
            Ok(Bookmark { id: r.get(0)?, url: r.get(1)?, title: r.get(2)?, folder: r.get(3)?, created: r.get(4)? })
        })?
        .collect()
    }

    pub fn bookmark_add(&self, url: &str, title: &str, folder: &str) -> rusqlite::Result<()> {
        self.db()
            .execute(
                "INSERT OR IGNORE INTO bookmarks(url, title, folder, created) VALUES (?1, ?2, ?3, ?4)",
                params![url, title, folder, now_ms()],
            )
            .map(|_| ())
    }

    pub fn bookmark_remove_url(&self, url: &str) -> rusqlite::Result<()> {
        self.db().execute("DELETE FROM bookmarks WHERE url = ?1", [url]).map(|_| ())
    }

    pub fn bookmark_remove(&self, id: i64) -> rusqlite::Result<()> {
        self.db().execute("DELETE FROM bookmarks WHERE id = ?1", [id]).map(|_| ())
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.db()
            .query_row("SELECT 1 FROM bookmarks WHERE url = ?1 LIMIT 1", [url], |_| Ok(()))
            .optional()
            .ok()
            .flatten()
            .is_some()
    }

    // ───────────── öneriler ─────────────

    /// Adres çubuğu / palet önerileri: önce yer imleri, sonra sık ve yakın zamanda ziyaret edilenler.
    /// Alan adının başı eşleşen sonuçlar öne alınır ("git" → github.com).
    pub fn suggest(&self, query: &str, limit: i64) -> rusqlite::Result<Vec<Suggestion>> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(vec![]);
        }
        let pat = like_pattern(q);
        let host_a = format!("://{}", q.to_lowercase());
        let host_b = format!("://www.{}", q.to_lowercase());
        let db = self.db();
        let mut out: Vec<Suggestion> = vec![];

        let mut st = db.prepare(
            "SELECT url, title FROM bookmarks WHERE url LIKE ?1 ESCAPE '\\' OR title LIKE ?1 ESCAPE '\\'
             ORDER BY (instr(lower(url), ?2) > 0 OR instr(lower(url), ?3) > 0) DESC LIMIT ?4",
        )?;
        for row in st.query_map(params![pat, host_a, host_b, limit], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))? {
            let (url, title) = row?;
            out.push(Suggestion { url, title, kind: "bookmark" });
        }

        let mut st = db.prepare(
            "SELECT url, title FROM history WHERE url LIKE ?1 ESCAPE '\\' OR title LIKE ?1 ESCAPE '\\'
             ORDER BY (instr(lower(url), ?2) > 0 OR instr(lower(url), ?3) > 0) DESC,
                      visit_count DESC, last_visit DESC
             LIMIT ?4",
        )?;
        for row in st.query_map(params![pat, host_a, host_b, limit], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))? {
            let (url, title) = row?;
            if !out.iter().any(|s| s.url == url) {
                out.push(Suggestion { url, title, kind: "history" });
            }
        }
        out.truncate(limit as usize);
        Ok(out)
    }

    // ───────────── Brave'den içe aktarma ─────────────

    pub fn import_brave(&self, user_data: &Path, profile: &str, temp_dir: &Path) -> Result<ImportResult, String> {
        let dir = user_data.join(profile);
        if !dir.is_dir() {
            return Err(format!("Brave profili bulunamadı: {}", dir.display()));
        }
        let mut res = ImportResult { profile: profile.into(), bookmarks: 0, history: 0, warnings: vec![] };

        // Yer imleri: düz JSON dosyası.
        match std::fs::read_to_string(dir.join("Bookmarks")) {
            Ok(text) => {
                let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                let mut found = vec![];
                if let Some(roots) = json.get("roots").and_then(|r| r.as_object()) {
                    for (key, node) in roots {
                        let base = match key.as_str() {
                            "bookmark_bar" => "Brave/Yer imleri çubuğu".to_string(),
                            "other" => "Brave/Diğer".to_string(),
                            "synced" => "Brave/Mobil".to_string(),
                            _ => continue,
                        };
                        for child in node.get("children").and_then(|c| c.as_array()).into_iter().flatten() {
                            collect_bookmarks(child, &base, &mut found);
                        }
                    }
                }
                let mut db = self.db();
                let tx = db.transaction().map_err(|e| e.to_string())?;
                for (url, title, folder) in found {
                    let n = tx
                        .execute(
                            "INSERT OR IGNORE INTO bookmarks(url, title, folder, created) VALUES (?1, ?2, ?3, ?4)",
                            params![url, title, folder, now_ms()],
                        )
                        .unwrap_or(0);
                    res.bookmarks += n;
                }
                tx.commit().map_err(|e| e.to_string())?;
            }
            // Hiç yer imi kaydedilmemiş profillerde dosya yoktur: hata değil.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => res.warnings.push(format!("Yer imleri okunamadı: {e}")),
        }

        // Geçmiş: Brave açıkken dosya kilitli olabilir; önce kopyasını alıyoruz.
        let tmp: PathBuf = temp_dir.join("brave-history-import.sqlite");
        match std::fs::copy(dir.join("History"), &tmp) {
            Ok(_) => {
                let r = self.import_chromium_history(&tmp);
                let _ = std::fs::remove_file(&tmp);
                match r {
                    Ok(n) => res.history = n,
                    Err(e) => res.warnings.push(format!("Geçmiş okunamadı: {e}")),
                }
            }
            Err(e) => res
                .warnings
                .push(format!("Geçmiş dosyası kopyalanamadı (Brave'i kapatıp tekrar dene): {e}")),
        }
        Ok(res)
    }

    fn import_chromium_history(&self, file: &Path) -> rusqlite::Result<usize> {
        let src = Connection::open_with_flags(file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut st = src.prepare(
            "SELECT url, title, visit_count, last_visit_time FROM urls
             WHERE hidden = 0 ORDER BY last_visit_time DESC LIMIT 50000",
        )?;
        // Chromium zamanı: 1601-01-01'den beri mikro saniye.
        const EPOCH_DELTA_MS: i64 = 11_644_473_600_000;
        let rows: Vec<(String, String, i64, i64)> = st
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)? / 1000 - EPOCH_DELTA_MS)))?
            .filter_map(Result::ok)
            .filter(|(u, ..)| recordable(u))
            .collect();

        let mut db = self.db();
        let tx = db.transaction()?;
        let mut n = 0;
        for (url, title, count, last) in rows {
            n += tx.execute(
                "INSERT INTO history(url, title, visit_count, last_visit) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(url) DO UPDATE SET
                   visit_count = max(history.visit_count, excluded.visit_count),
                   last_visit = max(history.last_visit, excluded.last_visit),
                   title = CASE WHEN history.title = '' THEN excluded.title ELSE history.title END",
                params![url, title, count.max(1), last],
            )?;
        }
        tx.commit()?;
        Ok(n)
    }
}

fn collect_bookmarks(node: &serde_json::Value, folder: &str, out: &mut Vec<(String, String, String)>) {
    match node.get("type").and_then(|t| t.as_str()) {
        Some("url") => {
            let url = node.get("url").and_then(|u| u.as_str()).unwrap_or_default();
            let name = node.get("name").and_then(|u| u.as_str()).unwrap_or_default();
            if recordable(url) {
                out.push((url.to_string(), name.to_string(), folder.to_string()));
            }
        }
        Some("folder") => {
            let name = node.get("name").and_then(|u| u.as_str()).unwrap_or_default();
            let path = format!("{folder}/{name}");
            if let Some(children) = node.get("children").and_then(|c| c.as_array()) {
                for c in children {
                    collect_bookmarks(c, &path, out);
                }
            }
        }
        _ => {}
    }
}

/// Brave'in kullanıcı verisi klasörü ve profil listesi.
pub fn brave_user_data() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    let p = PathBuf::from(local).join("BraveSoftware").join("Brave-Browser").join("User Data");
    p.is_dir().then_some(p)
}

pub fn brave_profiles(user_data: &Path) -> Vec<(String, String)> {
    let mut out = vec![];
    if let Ok(text) = std::fs::read_to_string(user_data.join("Local State")) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(cache) = v.pointer("/profile/info_cache").and_then(|c| c.as_object()) {
                for (dir, info) in cache {
                    let name = info.get("name").and_then(|n| n.as_str()).unwrap_or(dir).to_string();
                    out.push((dir.clone(), name));
                }
            }
        }
    }
    if out.is_empty() && user_data.join("Default").is_dir() {
        out.push(("Default".into(), "Default".into()));
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Store {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("kuzgun-test-{}-{}-{n}", std::process::id(), now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        Store::new(open(&dir.join("t.db")).unwrap())
    }

    #[test]
    fn history_and_suggest() {
        let s = mem();
        s.record_visit("https://github.com/tauri-apps/tauri", "Tauri");
        s.record_visit("https://github.com/tauri-apps/tauri", "");
        s.record_visit("https://docs.rs/tauri", "docs.rs tauri");
        s.record_visit("kuzgun:newtab", "x");
        let h = s.history("", 0, 10).unwrap();
        assert_eq!(h.len(), 2);
        let gh = h.iter().find(|e| e.url.contains("github")).unwrap();
        assert_eq!(gh.visit_count, 2);
        assert_eq!(gh.title, "Tauri");

        s.bookmark_add("https://gitlab.com", "GitLab", "").unwrap();
        let sug = s.suggest("git", 5).unwrap();
        assert_eq!(sug[0].kind, "bookmark");
        assert!(sug.iter().any(|x| x.url.contains("github")));
        assert!(s.is_bookmarked("https://gitlab.com"));
        s.bookmark_remove_url("https://gitlab.com").unwrap();
        assert!(!s.is_bookmarked("https://gitlab.com"));
    }

    #[test]
    fn like_is_escaped() {
        let s = mem();
        s.record_visit("https://a.com/100%25", "yuzde");
        s.record_visit("https://b.com/x", "b");
        assert_eq!(s.suggest("%", 10).unwrap().len(), 1);
    }

    #[test]
    fn brave_bookmark_tree() {
        let json = serde_json::json!([
            {"type":"url","name":"GH","url":"https://github.com"},
            {"type":"folder","name":"Dev","children":[{"type":"url","name":"MDN","url":"https://developer.mozilla.org"}]},
            {"type":"url","name":"js","url":"javascript:alert(1)"}
        ]);
        let mut out = vec![];
        for c in json.as_array().unwrap() {
            collect_bookmarks(c, "Brave/Yer imleri çubuğu", &mut out);
        }
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].2, "Brave/Yer imleri çubuğu");
        assert_eq!(out[1].2, "Brave/Yer imleri çubuğu/Dev");
    }
}
