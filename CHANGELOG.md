# Changelog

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
