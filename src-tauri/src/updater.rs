//! Otomatik güncelleme (tauri-plugin-updater). Sürümler imzalıdır: yalnızca tauri.conf.json'daki
//! genel anahtarla imzalanmış paketler kurulur. Güncelleme adresi config'ten gelir ([updates].endpoint).

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::{Update, UpdaterExt};

#[derive(Serialize)]
pub struct UpdateCheck {
    pub current: String,
    pub available: Option<UpdateInfo>,
}

#[derive(Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
    pub date: Option<String>,
}

fn endpoint(app: &AppHandle) -> Result<tauri::Url, String> {
    let url = crate::browser::call(app, |b| b.config.updates.endpoint.trim().to_string())?;
    if url.is_empty() {
        return Err("no_endpoint".into());
    }
    let parsed: tauri::Url = url.parse().map_err(|e| format!("{url}: {e}"))?;
    if parsed.scheme() != "https" {
        return Err("https_only".into());
    }
    Ok(parsed)
}

async fn find(app: &AppHandle) -> Result<Option<Update>, String> {
    let url = endpoint(app)?;
    let updater = app
        .updater_builder()
        .endpoints(vec![url])
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())?;
    updater.check().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<UpdateCheck, String> {
    let current = app.package_info().version.to_string();
    let available = find(&app).await?.map(|u| UpdateInfo {
        version: u.version.clone(),
        notes: u.body.clone(),
        date: u.date.map(|d| d.to_string()),
    });
    Ok(UpdateCheck { current, available })
}

/// İndirir, imzayı doğrular ve kurar. Windows'ta kurulum başlarken uygulama kapanır, ardından yeniden açılır.
#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), String> {
    let Some(update) = find(&app).await? else { return Err("no_update".into()) };
    // Kurulum uygulamayı kapatmadan önce oturum kaydedilsin.
    let _ = crate::browser::call(&app, |b| b.save_session());
    let mut done: u64 = 0;
    let progress_app = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                done += chunk as u64;
                let _ = progress_app.emit("update-progress", serde_json::json!({ "done": done, "total": total }));
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;
    app.restart();
}
