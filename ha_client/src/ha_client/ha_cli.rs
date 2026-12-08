use super::listener::HaEvent;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::fs::File;
use tokio::io::AsyncReadExt;
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use std::env;
#[cfg(unix)]
use std::os::unix::process::CommandExt;

use crate::models::{CliMsg, Dashboard, EntityInfo, HaCliMsg, UserMsg};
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
        self.send_debug_to_tui("INFO", "Daemon started. Waiting for TUI commands / HA events...");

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
                    // info!("Sent HA event '{}' (status {})", event_type, status);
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
        self.send_debug_to_tui("INFO", &format!("HA event received: {} ({})", event.event, event.entity_id));
        match event.event.as_str() {
            "shutdown" => {
                warn!("Shutdown event received from Home Assistant");
                self.send_debug_to_tui("WARN", "Shutdown event accepted (starting shutdown flow)");
                self.initiate_shutdown().await;
            }
            "script_on" => {
                self.send_debug_to_tui("INFO", "script_on event received");
                self.start_configured_script();
            }
            "script_off" => {
                self.send_debug_to_tui("INFO", "script_off event received");
                self.stop_configured_script();
            }
            other => {
                warn!("Unknown HA event '{}', ignoring", other);
                self.send_debug_to_tui("WARN", &format!("Unknown HA event ignored: {}", other));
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
        self.send_debug_to_tui("INFO", "Requesting HA states...");
        match self.client.get(&ha_url).send().await {
            Ok(response) => {
                let status = response.status();
                if !status.is_success() {
                    let body = response.text().await.unwrap_or_default();
                    warn!("Failed to fetch HA states: {} {}", status, body);
                    self.send_debug_to_tui("ERROR", &format!("States request failed: {}", status));
                    return HaCliMsg::DEBUG(format!(
                        "{:>6}ms [ERROR-DAEMON] Failed to fetch entities: {}",
                        self.start_time.elapsed().as_millis(),
                        status
                    ));
                }
                match response.json::<Vec<HaEntity>>().await {
                    Ok(body) => {
                        info!("Fetched HA-Entitys ({})", body.len());
                        self.send_debug_to_tui("INFO", &format!("Fetched {} entities", body.len()));
                        HaCliMsg::DATA(CliMsg {
                            entitys: body.iter().map(|hae| hae.entity_id.clone()).collect(),
                            debug_data: format!("{} Entities geladen", body.len()),
                            dashboard: Dashboard::Dashboard_SciFi,
                        })
                    }
                    Err(e) => {
                        error!("Failed to parse HA states response: {}", e);
                        self.send_debug_to_tui("ERROR", &format!("Parse states failed: {}", e));
                        HaCliMsg::DEBUG(format!(
                            "{:>6}ms [ERROR-DAEMON] Failed to parse entities: {}",
                            self.start_time.elapsed().as_millis(),
                            e
                        ))
                    }
                }
            }
            Err(e) => {
                error!("Failed to request HA states: {}", e);
                self.send_debug_to_tui("ERROR", &format!("States request failed: {}", e));
                HaCliMsg::DEBUG(format!(
                    "{:>6}ms [ERROR-DAEMON] Failed to fetch entities: {}",
                    self.start_time.elapsed().as_millis(),
                    e
                ))
            }
        }
    }

    async fn fetch_and_send_entity(&mut self, entity_id: &str) {
        let url = format!("{}/api/states/{}", Self::ha_base_url(), entity_id);
        match self.client.get(&url).send().await {
            Ok(resp) => {
                let status = resp.status();
                if !status.is_success() {
                    let body = resp.text().await.unwrap_or_default();
                    self.send_debug_to_tui("ERROR", &format!("Get {} failed: {} {}", entity_id, status, body));
                    return;
                }
                match resp.json::<HaEntity>().await {
                    Ok(entity) => {
                        let friendly_name = entity
                            .attributes
                            .get("friendly_name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let info = EntityInfo {
                            entity_id: entity.entity_id,
                            state: entity.state,
                            friendly_name,
                        };
                        let _ = self.to_tui.try_send(HaCliMsg::ENTITY(info));
                    }
                    Err(e) => {
                        self.send_debug_to_tui("ERROR", &format!("Parse entity {} failed: {}", entity_id, e));
                    }
                }
            }
            Err(e) => {
                self.send_debug_to_tui("ERROR", &format!("Get {} failed: {}", entity_id, e));
            }
        }
    }

    async fn toggle_entity(&mut self, entity_id: &str) {
        let domain = entity_id.split('.').next().unwrap_or("");
        let service = match domain {
            "light" | "switch" | "input_boolean" | "automation" | "script" | "fan" => "toggle",
            "button" | "input_button" => "press",
            "cover" => "toggle",
            "media_player" => "toggle",
            "lock" => "lock", // simple default; could be smarter later
            _ => {
                self.send_debug_to_tui("WARN", &format!("No toggle action mapped for domain '{}'", domain));
                return;
            }
        };

        let url = format!("{}/api/services/{}/{}", Self::ha_base_url(), domain, service);
        let payload = serde_json::json!({ "entity_id": entity_id });
        self.send_debug_to_tui("INFO", &format!("Calling {}.{} for {}", domain, service, entity_id));

        match self.client.post(&url).json(&payload).send().await {
            Ok(resp) => {
                let status = resp.status();
                if status.is_success() {
                    self.send_debug_to_tui("INFO", &format!("OK: {}.{} {}", domain, service, entity_id));
                    // refresh entity state after action
                    self.fetch_and_send_entity(entity_id).await;
                } else {
                    let body = resp.text().await.unwrap_or_default();
                    self.send_debug_to_tui("ERROR", &format!("Service call failed {}: {} {}", status, entity_id, body));
                }
            }
            Err(e) => {
                self.send_debug_to_tui("ERROR", &format!("Service call error for {}: {}", entity_id, e));
            }
        }
    }

    async fn handle_incoming(&mut self, msg: UserMsg) {
        info!("from tui over socket received something");
        self.send_debug_to_tui("INFO", &format!("TUI command received: {:?}", msg_name(&msg)));
        match msg {
            UserMsg::TERMINATE => {
                self.send_debug_to_tui("WARN", "Terminate requested by TUI");
                self.send_offline_status().await;
                self.stop();
            }
            UserMsg::RESET => {
                self.send_debug_to_tui("INFO", "Fetching entities from Home Assistant...");
                let entities = self.get_entities().await;
                let _ = self.to_tui.try_send(entities);
                self.send_debug_to_tui("INFO", "Entity list sent to TUI");
            }
            UserMsg::RESTART_DAEMON => {
                self.send_debug_to_tui("WARN", "Restart requested by TUI");
                self.restart_self().await;
            }
            UserMsg::GET_ENTITY(entity_id) => {
                self.fetch_and_send_entity(&entity_id).await;
            }
            UserMsg::TOGGLE_ENTITY(entity_id) => {
                self.toggle_entity(&entity_id).await;
            }
            _ => {
                warn!("Komischer UserMsg-Typ");
                self.send_debug_to_tui("WARN", "Unknown/unused TUI command received");
            }
        }
    }

    async fn restart_self(&mut self) {
        warn!("Restart requested by TUI");
        self.send_offline_status().await;

        let exe = match std::env::current_exe() {
            Ok(p) => p,
            Err(e) => {
                error!("Restart failed: could not resolve current executable: {}", e);
                self.send_debug_error("Restart fehlgeschlagen: current_exe() nicht verfügbar");
                return;
            }
        };

        let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
        info!("Restarting daemon via exec: {:?} {:?}", exe, args);

        #[cfg(unix)]
        {
            let err = Command::new(&exe).args(&args).exec();
            error!("Restart exec failed: {}", err);
            self.send_debug_error(&format!("Restart fehlgeschlagen: {}", err));
        }

        #[cfg(not(unix))]
        {
            match Command::new(&exe).args(&args).spawn() {
                Ok(_) => {
                    info!("Spawned replacement daemon process, exiting current process");
                    self.stop();
                }
                Err(e) => {
                    error!("Restart spawn failed: {}", e);
                    self.send_debug_error(&format!("Restart fehlgeschlagen: {}", e));
                }
            }
        }
    }

    fn send_debug_error(&mut self, msg: &str) {
        self.send_debug("ERROR", msg);
    }

    fn send_debug_info(&mut self, msg: &str) {
        self.send_debug("INFO", msg);
    }

    fn send_debug_to_tui(&self, level: &str, msg: &str) {
        let line = format!(
            "{:>6}ms [{}-DAEMON] {}",
            self.start_time.elapsed().as_millis(),
            level,
            msg
        );
        let _ = self.to_tui.try_send(HaCliMsg::DEBUG(line));
    }

    fn send_debug(&mut self, t: &str, s: &str) {
        self.send_debug_to_tui(t, s);
        match t {
            "ERROR" => error!("{}", s),
            "WARN" => warn!("{}", s),
            _ => info!("{}", s),
        }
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
            self.send_debug_to_tui("WARN", "script_on ignored: HA_SCRIPT_START/HA_SCRIPT_PATH not set");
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
                self.send_debug_to_tui("INFO", &format!("Script started (pid={}): {}", child.id(), script_path));
                self.script_child = Some(child);
            }
            Err(e) => {
                error!("Failed to start script command '{}': {}", script_path, e);
                self.send_debug_to_tui("ERROR", &format!("Failed to start script: {}", e));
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
                    self.send_debug_to_tui("INFO", "Stop command finished successfully");
                }
                Ok(status) => {
                    warn!("Stop command exited with status: {}", status);
                    self.send_debug_to_tui("WARN", &format!("Stop command exited with status: {}", status));
                }
                Err(e) => {
                    error!("Failed to execute stop command '{}': {}", stop_cmd, e);
                    self.send_debug_to_tui("ERROR", &format!("Failed to execute stop command: {}", e));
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
            self.send_debug_to_tui("WARN", "script_off ignored: no tracked process (configure HA_SCRIPT_STOP for custom stop)");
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
                    Ok(exit) => {
                        info!("Script stopped (pid={}), exit status: {}", pid, exit);
                        self.send_debug_to_tui("INFO", &format!("Script stopped (pid={}), exit: {}", pid, exit));
                    }
                    Err(e) => {
                        warn!("Script signaled but wait() failed (pid={}): {}", pid, e);
                        self.send_debug_to_tui("WARN", &format!("Script signaled but wait() failed (pid={}): {}", pid, e));
                    }
                }
                self.script_child = None;
            }
            Ok(status) => {
                warn!("Failed to send SIGTERM to script pid {} (kill exit status: {})", pid, status);
                self.send_debug_to_tui("WARN", &format!("Failed to SIGTERM script pid {}: {}", pid, status));
            }
            Err(e) => {
                warn!("Failed to execute kill command for pid {}: {}", pid, e);
                self.send_debug_to_tui("ERROR", &format!("Failed to execute kill for pid {}: {}", pid, e));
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

fn msg_name(msg: &UserMsg) -> &'static str {
    match msg {
        UserMsg::READY => "READY",
        UserMsg::RELOAD => "RELOAD",
        UserMsg::TERMINATE => "TERMINATE",
        UserMsg::RESET => "RESET",
        UserMsg::DEBUG => "DEBUG",
        UserMsg::RESTART_DAEMON => "RESTART_DAEMON",
        UserMsg::GET_ENTITY(_) => "GET_ENTITY",
        UserMsg::TOGGLE_ENTITY(_) => "TOGGLE_ENTITY",
    }
}
