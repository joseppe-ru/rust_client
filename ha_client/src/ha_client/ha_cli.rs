use super::listener::HaEvent;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::fs::File;
use tokio::io::AsyncReadExt;
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use std::env;

use crate::models::{CliMsg, Dashboard, HaCliMsg, UserMsg};
use crate::ha_client::listener::HaListener;

use tokio::sync::mpsc::{Receiver, Sender};
use log::{info, warn, error};

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct HaEntity {
    pub entity_id: String,
    state: String,
    attributes: Value,
    last_changed: String,
    #[serde(default)]
    last_reported: Option<String>,
    last_updated: String,
    pub(crate) context: Value,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Context {
    nods: String,
}

pub struct HAClient {
    from_tui: Receiver<UserMsg>,
    to_tui: Sender<HaCliMsg>,
    client: reqwest::Client,
    running: bool,
    start_time: std::time::Instant,
    script_child: Option<Child>,
}

impl HAClient {
    pub fn new(
        from_tui: Receiver<UserMsg>,
        to_tui: Sender<HaCliMsg>,
        start_time: std::time::Instant,
    ) -> Self {
        HAClient {
            from_tui,
            to_tui,
            client: Self::init_client(),
            running: true,
            start_time,
            script_child: None,
        }
    }

    pub async fn run(&mut self) -> Result<(), &'static str> {
        info!("Welcome to the HA-Client daemon");

        let mut ha_listener = HaListener::new(8080).await;
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(5));

        while self.running {
            tokio::select! {
                Some(msg) = self.from_tui.recv() => {
                    self.handle_incoming(msg).await;
                }

                _ = interval.tick() => {
                    self.heartbeat().await;
                }

                Some(event) = ha_listener.receiver.recv() => {
                    self.handle_ha_event(event).await;
                }
            }
        }

        Ok(())
    }

    fn ha_base_url() -> String {
        env::var("HA_URL")
            .unwrap_or_else(|_| "http://10.40.2.101:8123".to_string())
            .trim()
            .trim_end_matches('/')
            .to_string()
    }

    async fn send_ha_event(&self, event_type: &str, payload: serde_json::Value) {
        let url = format!("{}/api/events/{}", Self::ha_base_url(), event_type);
        match self.client.post(&url).json(&payload).send().await {
            Ok(resp) => {
                let status = resp.status();
                if status.is_success() {
                    info!("Sent HA event '{}' (status {})", event_type, status);
                } else {
                    let body = resp.text().await.unwrap_or_default();
                    warn!("HA event '{}' failed with status: {} (url: {}, body: {})", event_type, status, url, body);
                }
            }
            Err(e) => {
                warn!("HA event '{}' request failed: {} (url: {})", event_type, e, url);
            }
        }
    }

    async fn heartbeat(&mut self) -> Option<i16> {
        self.send_ha_event(
            "rust_tui_heartbeat",
            serde_json::json!({
                "source": "ha_client_daemon",
                "status": "online",
            }),
        )
        .await;
        None
    }

    async fn handle_ha_event(&mut self, event: HaEvent) {
        info!("HA-Event received: event='{}' entity_id='{}'", event.event, event.entity_id);
        match event.event.as_str() {
            "shutdown" => {
                warn!("Shutdown event received from Home Assistant");
                self.initiate_shutdown().await;
            }
            "script_on" => {
                self.start_configured_script();
            }
            "script_off" => {
                self.stop_configured_script();
            }
            other => {
                warn!("Unknown HA event '{}', ignoring", other);
            }
        }
    }

    fn init_client() -> reqwest::Client {
        let token = env::var("HA_TOKEN")
            .unwrap_or_else(|_| {
                panic!("HA_TOKEN environment variable not set. Set it with: export HA_TOKEN='your_token_here'");
            })
            .trim()
            .to_string();
        let mut headers = HeaderMap::new();
        let auth_value: String = String::from("Bearer ") + &token;
        headers.insert(AUTHORIZATION, auth_value.parse().expect("Invalid HA_TOKEN for Authorization header"));
        headers.insert(
            CONTENT_TYPE,
            reqwest::header::HeaderValue::from_static("application/json"),
        );
        reqwest::Client::builder()
            .default_headers(headers)
            .build()
            .unwrap()
    }

    async fn get_entities(&mut self) -> HaCliMsg {
        let ha_url = format!("{}/api/states", Self::ha_base_url());
        info!("Testing connection to HA at {}...", ha_url);
        let response = self.client.get(ha_url).send().await.unwrap();

        let body: Vec<HaEntity> = response.json::<Vec<HaEntity>>().await.unwrap();
        info!("Fetched HA-Entitys");

        HaCliMsg::DATA(CliMsg {
            entitys: body.iter().map(|hae| hae.entity_id.clone()).collect(),
            debug_data: "Sending Entitys...".to_string(),
            dashboard: Dashboard::Dashboard_SciFi,
        })
    }

    async fn handle_incoming(&mut self, msg: UserMsg) {
        info!("from tui over socket received something");
        match msg {
            UserMsg::TERMINATE => {
                self.send_offline_status().await;
                self.stop();
            }
            UserMsg::RESET => {
                let entities = self.get_entities().await;
                let _ = self.to_tui.try_send(entities);
            }
            _ => {
                warn!("Komischer UserMsg-Typ");
            }
        }
    }

    fn send_debug_error(&mut self, msg: &str) {
        self.send_debug("ERROR", msg);
    }

    fn send_debug_info(&mut self, msg: &str) {
        self.send_debug("INFO", msg);
    }

    fn send_debug(&mut self, t: &str, s: &str) {
        match self.to_tui.try_send(HaCliMsg::DEBUG(format!(
            "{:?}-[{}]: {}",
            self.start_time.elapsed().as_millis(),
            t,
            s
        ))) {
            Ok(_) => info!(""),
            Err(_) => warn!("MPC: communication failure, Queue full?"),
        };
    }

    fn stop(&mut self) {
        error!("Stopping HA-CLI");
        self.running = false;
    }

    async fn send_offline_status(&self) {
        self.send_ha_event(
            "rust_tui_status",
            serde_json::json!({
                "source": "ha_client_daemon",
                "status": "offline",
                "reason": "shutdown",
            }),
        )
        .await;
    }

    fn configured_script_start() -> Option<String> {
        env::var("HA_SCRIPT_START")
            .ok()
            .or_else(|| env::var("HA_SCRIPT_PATH").ok())
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    }

    fn configured_script_stop() -> Option<String> {
        env::var("HA_SCRIPT_STOP")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    }

    fn start_configured_script(&mut self) {
        // If a previous child already exited, clear it.
        if let Some(child) = self.script_child.as_mut() {
            match child.try_wait() {
                Ok(Some(status)) => {
                    info!("Previous script already exited with status: {}", status);
                    self.script_child = None;
                }
                Ok(None) => {
                    warn!("Script start requested, but script is already running");
                    return;
                }
                Err(e) => {
                    warn!("Could not check previous script status: {}", e);
                    self.script_child = None;
                }
            }
        }

        let Some(script_path) = Self::configured_script_start() else {
            warn!("No HA_SCRIPT_START/HA_SCRIPT_PATH configured; ignoring script_on event");
            return;
        };

        match Command::new("sh")
            .arg("-lc")
            .arg(&script_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => {
                info!("Started script command '{}' (pid={})", script_path, child.id());
                self.script_child = Some(child);
            }
            Err(e) => {
                error!("Failed to start script command '{}': {}", script_path, e);
            }
        }
    }

    fn stop_configured_script(&mut self) {
        // Prefer explicit stop command if configured.
        if let Some(stop_cmd) = Self::configured_script_stop() {
            info!("Running configured stop command: {}", stop_cmd);
            match Command::new("sh")
                .arg("-lc")
                .arg(&stop_cmd)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
            {
                Ok(status) if status.success() => {
                    info!("Stop command finished successfully");
                }
                Ok(status) => {
                    warn!("Stop command exited with status: {}", status);
                }
                Err(e) => {
                    error!("Failed to execute stop command '{}': {}", stop_cmd, e);
                }
            }
            // Clear tracked child if it has exited.
            if let Some(child) = self.script_child.as_mut() {
                if let Ok(Some(_)) = child.try_wait() {
                    self.script_child = None;
                }
            }
            return;
        }

        let Some(child) = self.script_child.as_mut() else {
            warn!("Script stop requested, but no running script process is tracked (set HA_SCRIPT_STOP for custom stop logic)");
            return;
        };

        match child.try_wait() {
            Ok(Some(status)) => {
                info!("Script already exited with status: {}", status);
                self.script_child = None;
                return;
            }
            Ok(None) => {}
            Err(e) => {
                warn!("Could not check script status before stopping: {}", e);
            }
        }

        let pid = child.id();
        info!("Stopping script process (pid={}) via SIGTERM", pid);
        let kill_result = Command::new("kill")
            .arg("-TERM")
            .arg(pid.to_string())
            .status();

        match kill_result {
            Ok(status) if status.success() => {
                // Reap process to avoid zombie.
                match child.wait() {
                    Ok(exit) => info!("Script stopped (pid={}), exit status: {}", pid, exit),
                    Err(e) => warn!("Script signaled but wait() failed (pid={}): {}", pid, e),
                }
                self.script_child = None;
            }
            Ok(status) => {
                warn!("Failed to send SIGTERM to script pid {} (kill exit status: {})", pid, status);
            }
            Err(e) => {
                warn!("Failed to execute kill command for pid {}: {}", pid, e);
            }
        }
    }

    async fn initiate_shutdown(&mut self) {
        warn!("SHUTDOWN eingeleitet");

        let client = self.client.clone();
        let ha_url = Self::ha_base_url();

        tokio::spawn(async move {
            let mouse_movement = async {
                match File::open("/dev/input/mice").await {
                    Ok(mut file) => {
                        let mut buf = [0u8; 3];
                        let _ = file.read_exact(&mut buf).await;
                    }
                    Err(_) => {
                        error!("Berechtigungsproblem beim Shutdown");
                        std::future::pending::<()>().await;
                    }
                }
            };

            let timeout = tokio::time::sleep(Duration::from_secs(10));
            tokio::pin!(timeout);

            tokio::select! {
                _ = timeout => {
                    info!("Shutdown Now");
                    // explicit offline before actual poweroff
                    let url = format!("{}/api/events/rust_tui_status", ha_url);
                    let payload = serde_json::json!({
                        "source": "ha_client_daemon",
                        "status": "offline",
                        "reason": "poweroff"
                    });
                    let _ = client.post(&url).json(&payload).send().await;

                    let result = Command::new("systemctl")
                        .arg("poweroff")
                        .spawn();
                    if let Err(e) = result {
                        error!("Konnte Shutdown nicht ausführen: {}", e);
                    }
                }

                _ = mouse_movement => {
                    info!("Shutdown Abgebrochen");
                }
            }
        });
    }
}
