# Rust TUI Bridge (Home Assistant Custom Component)

Diese Integration verbindet den `ha_client` Daemon mit Home Assistant.

## Funktionen

### Verfügbare Entities
- **Button: Shutdown** – sendet `shutdown` an den Daemon (`POST /ha-event`)  
  (Der Daemon startet den Shutdown nur bei exakt diesem Event.)
- **Button: Script Start** – sendet `script_on` an den Daemon
- **Button: Script Stop** – sendet `script_off` an den Daemon
- **Binary Sensor: Online** – zeigt Online/Offline-Status des Daemons
- **Sensor: Zuletzt Online** – Zeitstempel des letzten Heartbeats

### Heartbeat / Online-Status

#### Vom Daemon gesendet (Push)
Der Daemon sendet periodisch:
- Event: `rust_tui_heartbeat`
- Endpoint: `POST <HA_URL>/api/events/rust_tui_heartbeat`
- Payload:
  ```json
  {"source":"ha_client_daemon","status":"online"}
  ```

Beim Shutdown sendet der Daemon zusätzlich:
- Event: `rust_tui_status`
- Endpoint: `POST <HA_URL>/api/events/rust_tui_status`
- Payload:
  ```json
  {"source":"ha_client_daemon","status":"offline","reason":"poweroff"}
  ```

#### In Home Assistant ausgewertet
- `rust_tui_heartbeat` setzt `Online` auf an und aktualisiert `Zuletzt Online`
- `rust_tui_status` mit `offline` setzt `Online` sofort aus
- Watchdog: wenn länger kein Heartbeat kommt (Timeout > Heartbeat-Intervall), wird `Online` automatisch aus

## Daemon Events (HA -> Daemon)

Die Buttons senden HTTP POSTs an:
`http://<tui_ip>:<tui_port>/ha-event`

Payload:
```json
{"event":"<event_name>","entity_id":"<ha_entity_id>"}
```

Unterstützte Events (exakt gematcht):
- `shutdown` -> startet den Shutdown-Ablauf im Daemon (mit Abbruchmöglichkeit per Mausbewegung)
- `script_on` -> startet das konfigurierte Script/Kommando
- `script_off` -> stoppt das Script (per Stop-Kommando oder per SIGTERM für den gestarteten Prozess)

## Script ausführen (frei belegbares Event)

### Einfache Variante (ein Pfad)
Setze auf dem Daemon-PC:
- `HA_SCRIPT_PATH` = Pfad/Befehl zum Starten

Beispiel:
```bash
export HA_SCRIPT_PATH='/home/jo/scripts/start-my-app.sh'
```

`script_on` startet diesen Befehl. `script_off` sendet SIGTERM an den gestarteten Prozess (nur wenn der Daemon ihn selbst gestartet hat).

### Empfohlene Variante (Start + Stop getrennt, robuster)
Setze:
- `HA_SCRIPT_START` = Befehl zum Starten
- `HA_SCRIPT_STOP` = Befehl zum Stoppen

Beispiel:
```bash
export HA_SCRIPT_START='/home/jo/scripts/my-app-start.sh'
export HA_SCRIPT_STOP='/home/jo/scripts/my-app-stop.sh'
```

Das ist der elegante Weg, wenn deine App z. B.:
- einen eigenen Prozessnamen/PID-File nutzt
- per `systemctl --user start/stop ...` gesteuert werden soll
- bereits im Hintergrund läuft und nicht als direkter Child-Prozess sauber stoppbar ist

### Wo liegen die Scripts?
Am besten in einem festen Pfad auf dem Rechner, auf dem der **Daemon** läuft, z. B.:
- `/home/<user>/.local/bin/`
- `/home/<user>/scripts/`

Wichtig: ausführbar machen (`chmod +x ...`) und Shebang setzen (z. B. `#!/usr/bin/env bash`).

## Hinweise

- `HA_TOKEN` muss als Umgebungsvariable gesetzt sein.
- `HA_URL` ist optional (Default im Code: `http://10.40.2.101:8123`).
- Der Daemon lauscht für HA-Events auf Port `8080` (`/ha-event`).
