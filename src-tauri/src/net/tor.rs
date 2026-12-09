//! Tor modu: Tor Projesi'nin Rust istemcisi Arti tarayıcının içinde çalışır (harici tor.exe yok).
//! Her çalışma alanı ayrı bir yalıtım belirteci kullanır: farklı alanların trafiği aynı devreden geçmez.
//! "Yeni kimlik" belirteci yeniler ve o alanın açık bağlantılarını keser.

use arti_client::{IsolationToken, StreamPrefs, TorClient, TorClientConfig, config::TorClientConfigBuilder};
use futures::StreamExt;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};
use tokio::sync::OnceCell;
use tor_rtcompat::PreferredRuntime;

type Client = TorClient<PreferredRuntime>;

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TorStatus {
    /// off | starting | ready | error
    pub state: &'static str,
    pub progress: f32,
    pub message: String,
}

pub struct Tor {
    app: AppHandle,
    dir: PathBuf,
    client: OnceCell<Arc<Client>>,
    status: Mutex<TorStatus>,
    isolation: Mutex<HashMap<String, IsolationToken>>,
}

impl Tor {
    pub fn new(app: AppHandle, dir: PathBuf) -> Self {
        Tor {
            app,
            dir,
            client: OnceCell::new(),
            status: Mutex::new(TorStatus { state: "off", ..Default::default() }),
            isolation: Mutex::new(HashMap::new()),
        }
    }

    pub fn status(&self) -> TorStatus {
        self.status.lock().unwrap().clone()
    }

    fn set_status(&self, state: &'static str, progress: f32, message: String) {
        let s = TorStatus { state, progress, message };
        *self.status.lock().unwrap() = s.clone();
        let _ = self.app.emit("tor-status", s);
    }

    /// İstemciyi oluşturup ağa bağlar (yalnızca ilk çağrıda); hazır olana kadar bekler.
    pub async fn client(&self) -> Result<Arc<Client>, String> {
        self.client
            .get_or_try_init(|| async {
                self.set_status("starting", 0.0, String::new());
                let cfg: TorClientConfig =
                    TorClientConfigBuilder::from_directories(self.dir.join("state"), self.dir.join("cache"))
                        .build()
                        .map_err(|e| e.to_string())?;
                let client = TorClient::builder().config(cfg).create_unbootstrapped().map_err(|e| e.to_string())?;

                // İlerlemeyi kabuğa bildir.
                let mut events = client.bootstrap_events();
                let app = self.app.clone();
                tokio::spawn(async move {
                    while let Some(ev) = events.next().await {
                        let msg = ev.to_string();
                        let _ = app.emit(
                            "tor-status",
                            TorStatus {
                                state: if ev.ready_for_traffic() { "ready" } else { "starting" },
                                progress: ev.as_frac(),
                                message: msg,
                            },
                        );
                        if ev.ready_for_traffic() {
                            break;
                        }
                    }
                });

                match client.bootstrap().await {
                    Ok(()) => {
                        self.set_status("ready", 1.0, String::new());
                        Ok(client)
                    }
                    Err(e) => {
                        self.set_status("error", 0.0, e.to_string());
                        Err(e.to_string())
                    }
                }
            })
            .await
            .cloned()
    }

    /// Arka planda başlat (mod Tor'a alındığında hemen bağlanmaya başlasın).
    pub fn warm_up(self: &Arc<Self>) {
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            let _ = me.client().await;
        });
    }

    fn token(&self, ws: &str) -> IsolationToken {
        *self.isolation.lock().unwrap().entry(ws.to_string()).or_insert_with(IsolationToken::new)
    }

    pub fn new_identity(&self, ws: &str) {
        self.isolation.lock().unwrap().insert(ws.to_string(), IsolationToken::new());
    }

    pub async fn connect(&self, ws: &str, host: &str, port: u16) -> Result<arti_client::DataStream, String> {
        let client = self.client().await?;
        let mut prefs = StreamPrefs::new();
        prefs.set_isolation(self.token(ws));
        prefs.connect_to_onion_services(arti_client::config::BoolOrAuto::Explicit(true));
        client.connect_with_prefs((host, port), &prefs).await.map_err(|e| e.to_string())
    }
}
