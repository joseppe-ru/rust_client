# Rust TUI Bridge (Home Assistant Custom Component)

Diese Integration verbindet den `ha_client` Daemon mit Home Assistant.

## Heartbeat / Online-Status

### Vom Daemon gesendet (Push)
Der Daemon sendet periodisch:

- Event: `rust_tui_heartbeat`
- Endpoint: `POST <HA_URL>/api/events/rust_tui_heartbeat`
- Payload:
  ```json
  {
    "source": "ha_client_daemon",
    "status": "online"
  }
  ```

Zusätzlich sendet der Daemon beim eingeleiteten Shutdown ein explizites Status-Event:

- Event: `rust_tui_status`
- Endpoint: `POST <HA_URL>/api/events/rust_tui_status`
- Payload:
  ```json
  {
    "source": "ha_client_daemon",
    "status": "offline",
    "reason": "shutdown"
  }
  ```

### In Home Assistant ausgewertet
Die Integration:
- hört auf `rust_tui_heartbeat` und `rust_tui_status`
- aktualisiert **Zuletzt Online** (Timestamp)
- setzt **Online** (Binary Sensor) auf `on/off`

### Watchdog (empfohlen)
Zusätzlich gibt es in der Integration einen Watchdog:
- Heartbeat-Intervall (Daemon): 5 Sekunden
- Watchdog-Timeout (HA): 15 Sekunden

Wenn länger kein Heartbeat kommt, wird der Status automatisch auf `offline` gesetzt.
Ein explizites `offline`-Event setzt den Status sofort auf `offline` (konfliktfrei, da beide denselben Zustand steuern).

## Konfiguration

- `HA_TOKEN` (Daemon, Pflicht): Home Assistant Long-Lived Token (wird im Daemon per Env gelesen)
- `HA_URL` (Daemon, optional): Default `http://10.40.2.101:8123`

## Hinweis

Das ist ein robustes lokales Setup ohne Polling. Für noch sauberere Lifecycle-Signale könnte man später zusätzlich ein `online`-Event beim Start senden.
