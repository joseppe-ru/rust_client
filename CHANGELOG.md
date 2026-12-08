# Changelog

## v1.0.0 - 2026-12-08

### Added
- **TUI-Upgrade (Ratatui):** Neues 3-Spalten-Layout mit Entity-Liste (links), Schnellübersicht/Detailbereich (Mitte) und Daemon/TUI-Log (rechts).
- **Entity-Steuerung aus der TUI:** Auswahl einer Entity lädt Status (`GET_ENTITY`) und `Enter` sendet eine Aktion/Toggle (`TOGGLE_ENTITY`) über den Daemon an Home Assistant.
- **TUI-Aktionsmenü:** Popup-Menü (`m`) für Reload, Daemon-Neustart, Daemon-Stop und TUI schließen.
- **Bidirektionaler Socket-Request/Response-Flow erweitert:** Neue Nachrichten für Entity-Statusabfragen und Service-Aktionen.

### Changed
- **Unix-Socket-Protokoll robuster:** Länge-präfixiertes Framing + Puffer-Drain für große Nachrichten (fix für Decode-Fehler bei großen Entity-Listen).
- **TUI-Logs lesbarer:** Neueste Logzeilen oben, kompakte/gekürzte Einträge, Rendering auf sichtbaren Bereich begrenzt.
- **Nix/Release-Build:** `flake.nix` baut jetzt explizit als Release (`buildType = "release"`) und Versionen auf `1.0.0` angehoben.

### Notes
- Daemon und TUI müssen nach dem Protokoll-Update gemeinsam neu gebaut/gestartet werden.

## v0.4.0 - 2026-12-08

### Added
- **Freie Script-Events (HA -> Daemon):** Neue Buttons/Events `script_on` und `script_off` zum Starten/Stoppen eines lokal konfigurierten Scripts/Kommandos.
- **Script-Konfiguration per Env:** `HA_SCRIPT_START` (Start), `HA_SCRIPT_STOP` (Stop, optional aber empfohlen), Fallback `HA_SCRIPT_PATH` für Start.

### Changed
- **Home Assistant Integration:** Mute-Button/-Switch entfernt. Shutdown-Button bleibt erhalten (gleiche `unique_id`).
- **Shutdown-Sicherheit:** Daemon löst Shutdown nur noch bei explizitem Event `shutdown` aus (Event-Matching statt implizitem Verhalten).
- **Daemon-Logs/Diagnostik:** TUI/Daemon-Logtexte korrigiert; HA-Request-Fehler werden mit URL/Status/Body geloggt (hilft bei 401-Debugging).

## v0.3.0 - 2026-12-08

### Added
- **Heartbeat (Daemon → Home Assistant):** Der Daemon sendet periodisch ein `rust_tui_heartbeat`-Event an Home Assistant (`POST /api/events/rust_tui_heartbeat`) mit `status: online`.
- **Expliziter Offline-Status:** Der Daemon sendet bei geordnetem Stop/Shutdown ein `rust_tui_status`-Event mit `status: offline` (z. B. bei `TERMINATE` oder vor `poweroff`).
- **Watchdog in der Home-Assistant-Integration:** Erkennt fehlende Heartbeats und setzt den Status auf offline, wenn länger kein Heartbeat ankommt.
- **Online-Binary-Sensor in HA:** Neue `Online`-Entität (Connectivity) zusätzlich zum bestehenden `Zuletzt Online`-Timestamp-Sensor.

### Changed
- **Projekt umbenannt:** `ha_tui` → `ha_client` (Paket/Ordner/Imports), konsistente Benennung der Komponenten als `tui` (Frontend) und `daemon` (Backend).
- **Konfiguration des HA-Tokens:** Token wird aus der Umgebungsvariable `HA_TOKEN` gelesen (nicht mehr hardcoded).
- **Logging:** Logger in `daemon` und `tui` auf explizites `INFO`-Level gesetzt (stabile Ausgabe statt env-abhängigem Default).
- **HA-Integration aktualisiert:** Push-basierte Statusauswertung über Events (`rust_tui_heartbeat`, `rust_tui_status`) statt nur vorbereiteter Sensor-Logik.

### Notes
- `HA_URL` ist optional per Umgebungsvariable setzbar (Default im Code: `http://10.40.2.101:8123`).
- Der Online-Status basiert auf Heartbeat + Watchdog; ein explizites Offline-Event beschleunigt den Statuswechsel beim Shutdown.
