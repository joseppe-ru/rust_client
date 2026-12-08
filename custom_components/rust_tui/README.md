# Rust TUI Bridge - Home Assistant Custom Component

> Python Custom Components für Rust TUI Integration mit Home Assistant

## 📋 Überblick

Das `rust_tui` Custom Component ist eine Home Assistant Python-Integration, die als Brücke zwischen Home Assistant und dem Rust TUI Client dient. Die Integration ermöglicht:

- **Bidirektionale Kommunikation** zwischen HA und Rust TUI
- **Live Status Updates** über einen dedizierten Sensor
- **Remote Control** durch Switch und Button Components
- **Einfache Installation** über HA Settings → Integrations

## 🏗️ Architektur

```
┌─────────────────────────────────────────────────────────────┐
│              Home Assistant (Python)                        │
│         ┌─────────────────────────────────────────┐        │
│         │   custom_components/rust_tui/           │        │
│         │  ┌──────────┐  ┌──────────┐  ┌────────┐│        │
│         │  │  sensor  │  │  switch  │  │ button││        │
│         │  └──────────┘  └──────────┘  └────────┘│        │
│         │         │          │          │        │        │
│         │         └──────────┴──────────┘        │        │
│         │              HTTP Bridge                │        │
│         └──────────┬──────────┬──────────────────┘        │
└────────────────────┼──────────┼────────────────────────────┘
                     │           │
                     │ HTTP Post │ HTTP Post
                     ▼           ▼
┌─────────────────────────────────────────────────────────────┐
│              Rust TUI Client (Optional)                     │
│         ┌─────────────────────────────────────────┐        │
│         │           HTTP Server                   │        │
│         │         /ha-event endpoint              │        │
│         └─────────────────────────────────────────┘        │
└─────────────────────────────────────────────────────────────┘
```

### Komponenten-Überblick

```
┌─────────────────────────────────────────────────────────────┐
│                    Rust TUI Bridge                          │
│                                                             │
│  ┌─────────────────────────────────────────────────────┐   │
│  │  __init__.py    # Hauptmodul & Entry Setup          │   │
│  │  config_flow.py # UI Konfigurations Dialog         │   │
│  │  const.py       # Konstanten & Konfiguration       │   │
│  └─────────────────────────────────────────────────────┘   │
│                           │                                 │
│  ┌─────────────────────────────────────────────────────┐   │
│  │  sensor.py      # "Zuletzt Online" Sensor          │   │
│  │  switch.py      # "Mute" Switch                    │   │
│  │  button.py      # "Shutdown" Button                │   │
│  └─────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
```

## 📁 Module Struktur

```
custom_components/rust_tui/
├── manifest.json       # HA Integration Manifest
├── __init__.py         # Hauptmodul & Entry Setup
├── config_flow.py      # UI Konfigurations Flow
├── const.py            # Konstanten & Konfiguration
├── sensor.py           # Status Sensor Component
├── switch.py           # Mute Switch Component
├── button.py           # Trigger Button Component
└── README.md           # Diese Dokumentation
```

## 🔧 Komponenten

### 1. `__init__.py` - Hauptmodul

Das Hauptmodul initialisiert die Integration und verwaltet Config Entries.

**Hauptfunktionen:**

- **`async_setup_entry()`**: Setzt die Integration für einen Config Entry auf
  - Speichert Konfigurationsdaten in `hass.data[DOMAIN]`
  - Forwardet Setup zu allen Plattformen (sensor, switch, button)

- **`async_unload_entry()`**: Entlädt die Integration
  - Unloadet alle Plattformen
  - Entfernt Config Entry aus `hass.data`

**Beispiel:**
```python
async def async_setup_entry(hass: HomeAssistant, entry: ConfigEntry) -> bool:
    hass.data.setdefault(DOMAIN, {})
    hass.data[DOMAIN][entry.entry_id] = entry.data
    
    # Forward Setup zu allen Plattformen
    await hass.config_entries.async_forward_entry_setups(entry, PLATFORMS)
    return True
```

### 2. `config_flow.py` - Config Flow

Verwaltet die Benutzeroberfläche für die Integration Konfiguration.

**Features:**

- **User Step**: Interaktive UI für manuelle Installation
- **IP & Port Konfiguration**: Erfordert TUI Server Adresse
- **Automatische Validierung**: Prüft Verbindbarkeit (TODO)

**Konfigurationsparameter:**

| Parameter | Typ | Default | Beschreibung |
|-----------|-----|---------|--------------|
| `tui_ip` | String | `192.168.1.X` | IP Adresse des Rust TUI Servers |
| `tui_port` | Port | `8080` | HTTP Port des Rust TUI Servers |

**Verwendung:**
```python
# Wird aufgerufen, wenn User Integration über HA UI hinzufügt
async def async_step_user(self, user_input=None):
    if user_input is not None:
        # Validierung und Erstellen von Config Entry
        return self.async_create_entry(
            title=f"Rust TUI ({user_input[CONF_TUI_IP]})", 
            data=user_input
        )
```

### 3. `const.py` - Konstanten

Zentralisierte Konstanten für die Integration:

```python
DOMAIN = "rust_tui"              # Integration Domain
CONF_TUI_IP = "tui_ip"           # Config Key für TUI IP
CONF_TUI_PORT = "tui_port"       # Config Key für TUI Port
```

### 4. `sensor.py` - Status Sensor

**`RustTuiLastOnlineSensor`**: Zeigt an, wann die Rust TUI zuletzt aktiv war.

**Features:**
- **Device Class**: `SensorDeviceClass.TIMESTAMP`
- **Icon**: `mdi:clock-check-outline`
- **Auto-Update**: HA zeigt Zeit als "vor X Minuten" an

**Verwendung:**
- Überwacht die Verfügbarkeit der Rust TUI
- Zeigt Live Status im HA Dashboard
- Dient als Health Check für die Integration

```python
class RustTuiLastOnlineSensor(SensorEntity):
    def __init__(self, ip: str):
        self._attr_name = "Zuletzt Online"
        self._attr_unique_id = f"rust_tui_last_online_{ip}"
        self._attr_icon = "mdi:clock-check-outline"
        self._attr_device_class = SensorDeviceClass.TIMESTAMP
        self._attr_native_value = None
    
    def update_last_online(self, new_time: datetime):
        """Update das Last-Online Timestamp."""
        self._attr_native_value = new_time
        self.async_write_ha_state()  # HA UI automatisch aktualisieren
```

### 5. `switch.py` - Mute Switch

**`RustTuiMuteSwitch`**: Ermöglicht Remote Control über Mute Funktion.

**Features:**
- **Icon**: `mdi:volume-off`
- **HTTP Bridge**: Sendet Commands an Rust TUI `/ha-event` endpoint
- **State Sync**: Automatische Synchronisation mit TUI State

**Commands:**
| Action | HA Method | Beschreibung |
|--------|-----------|--------------|
| `mute_on` | `async_turn_on()` | Stummschalten AN |
| `mute_off` | `async_turn_off()` | Stummschalten AUS |

**HTTP Payload:**
```json
{
  "event": "mute_on",
  "entity_id": "switch.rust_tui_mute_192.168.1.100_8080"
}
```

### 6. `button.py` - Trigger Button

**`RustTuiTriggerButton`**: Sendet Signale an die Rust TUI.

**Features:**
- **Icon**: `mdi:terminal`
- **Typ**: ButtonEntity (einmalige Aktion)
- **HTTP Bridge**: Sendet Button-Press Event an TUI

**Verwendung:**
- `async_press()`: Wird aufgerufen, wenn Button in HA gedrückt wird
- Sendet JSON Event an `/ha-event` endpoint
- Dient für Remote Actions (Shutdown, Reload, etc.)

**HTTP Payload:**
```json
{
  "event": "button_pressed",
  "entity_id": "button.rust_tui_shut_192.168.1.100_8080"
}
```

## 🌐 HTTP API

### Endpoints

#### `/ha-event` - Event Endpoint

Empfangt Events von Home Assistant Custom Components.

**Request:**
```http
POST /ha-event
Content-Type: application/json

{
  "event": "<event_type>",
  "entity_id": "<entity_id>"
}
```

**Event Types:**

| Event | Beschreibung | TUI Action |
|-------|--------------|------------|
| `mute_on` | Mute an | Stummschalten aktivieren |
| `mute_off` | Mute aus | Stummschalten deaktivieren |
| `button_pressed` | Button gedrückt | Aktion ausführen |
| `reload` | Reload | Dashboard neu laden |
| `terminate` | Terminate | TUI beenden |
| `debug` | Debug | Debug-Info anzeigen |

**Response:**
```http
200 OK
```

**Response Body (bei Erfolg):**
```json
{
  "status": "ok",
  "message": "Command received"
}
```

## 📊 Datenfluss

### HA → Rust TUI

```mermaid
sequenceDiagram
    participant HA as Home Assistant
    participant Sensor as RustTuiLastOnlineSensor
    participant Switch as RustTuiMuteSwitch
    participant Button as RustTuiTriggerButton
    participant HTTP as HTTP Server
    
    Note over HA, HTTP: HA Component Action
    HA->>Sensor: update_last_online(time)
    Sensor->>HTTP: HTTP Request (ping/health)
    
    HA->>Switch: async_turn_on/off()
    Switch->>HTTP: POST /ha-event {event: mute_on/off}
    
    HA->>Button: async_press()
    Button->>HTTP: POST /ha-event {event: button_pressed}
    
    HTTP-->>HA: 200 OK
    HTTP-->>HA: Event Response
```

### Rust TUI → HA

```mermaid
sequenceDiagram
    participant TUI as Rust TUI
    participant HTTP as HTTP Server
    participant Sensor as RustTuiLastOnlineSensor
    
    Note over TUI, HTTP: TUI Sends Event
    TUI->>HTTP: POST /ha-event {event: state_update}
    
    HTTP-->>Sensor: 200 OK
    Sensor->>Sensor: update_last_online()
    Sensor->>HA: async_write_ha_state()
    
    Note over HA: HA UI aktualisiert sich
```

## 🔧 Konfiguration

### Installation

1. **Hinzufügen der Integration:**
   - Home Assistant → Settings → Devices & Services
   - Integration hinzufügen → "Rust TUI Bridge"

2. **Konfiguration:**
   ```
   TUI IP: 192.168.1.X
   TUI Port: 8080
   ```

3. **Speichern & Verbinden**

### Rust TUI Server

Der Rust TUI Server muss laufen und den HTTP Server bereitstellen:

```bash
# TUI Starten (HTTP Feature aktivieren)
cargo run --bin tui --features tui

# Oder separat den HA-Client starten
cargo run --bin ha-client
```

**Ports:**
- HTTP: `8080` (standardmäßig)
- Unix Socket: `/run/home-assistant/socket` (optional)

### Konfigurationsdaten

Nach Installation wird die Konfiguration gespeichert:

```python
hass.data["rust_tui"][entry.entry_id] = {
    "tui_ip": "192.168.1.100",
    "tui_port": 8080
}
```

## 🐛 Debugging

### Logs aktivieren

In Home Assistant:

```python
# In configuration.yaml
logger:
  default: warning
  logs:
    custom_components.rust_tui: debug
```

### Häufige Probleme

#### 1. Verbindungsaufbau fehlschlägt

**Symptom:** Sensor zeigt `None` oder `Connection Error`

**Lösung:**
- TUI Server läuft und erreichbar?
- Firewall erlaubt HTTP auf Port 8080?
- IP Adresse korrekt?

```bash
# Testen der Verbindbarkeit
curl http://192.168.1.100:8080/ha-event
```

#### 2. Events nicht empfangen

**Symptom:** Button/Switch Aktionen haben keine Wirkung

**Lösung:**
- Rust TUI Server läuft?
- HTTP Endpoint `/ha-event` existiert?
- Logs zeigen Fehler?

```bash
# Rust TUI mit Debug Logs
RUST_LOG=debug cargo run --bin tui
```

#### 3. State Synchronisation

**Symptom:** HA State != TUI State

**Lösung:**
- TUI sendet Event nach State Change?
- HA `async_write_ha_state()` wird aufgerufen?
- Event Payload korrekt?

## 📦 Dependencies

### Python Dependencies

| Paket | Version | Purpose |
|-------|---------|---------|
| **homeassistant** | Core | Home Assistant Framework |
| **voluptuous** | 0.12.0 | Config Validation |
| **aiohttp** | 3.8.0 | Async HTTP Client |

### Installation

Automatisch via `manifest.json`:

```json
"requirements": [
  "voluptuous>=0.12.0",
  "aiohttp>=3.8.0"
]
```

## 🧪 Testing

### Manuelles Testen

1. **Starte Rust TUI Server:**
   ```bash
   cargo run --bin tui --features tui
   ```

2. **Starte Rust TUI HTTP Server separat:**
   ```bash
   cargo run --bin tui --features http
   ```

3. **Teste HTTP Endpoint:**
   ```bash
   curl http://localhost:8080/ha-event \
        -X POST \
        -H "Content-Type: application/json" \
        -d '{"event": "test", "entity_id": "button.test"}'
   ```

4. **Add Integration in HA:**
   - Settings → Devices & Services → Add Integration
   - Rust TUI Bridge hinzufügen
   - Konfiguriere IP und Port

5. **Teste Komponenten:**
   - **Sensor**: Prüfe "Zuletzt Online" Timestamp
   - **Switch**: Schalte Mute an/aus
   - **Button**: Drücke Shutdown Button

### Unit Tests

```bash
# Im Project Directory
cd custom_components/rust_tui
python -m pytest
```

## 📝 Message Protocol

### Event Payload Format

```json
{
  "event": "<event_type>",
  "entity_id": "<entity_id>",
  "additional_data": {
    // Optionaler Zusatzdaten
  }
}
```

### Event Types

| Event | Beschreibung | Payload | Response |
|-------|--------------|---------|----------|
| `ready` | TUI Ready | None | `{"status": "ok"}` |
| `state_update` | State Change | `{"entity_id": "...", "state": "..."}` | `{"status": "ok", "entity_id": "..."}` |
| `mute_on` | Mute On | `{"entity_id": "..."}` | `{"status": "ok"}` |
| `mute_off` | Mute Off | `{"entity_id": "..."}` | `{"status": "ok"}` |
| `reload` | Reload | None | `{"status": "ok"}` |
| `terminate` | Terminate | None | `{"status": "terminated"}` |
| `debug` | Debug Info | None | `{"debug": "..."}` |
| `button_pressed` | Button Press | `{"entity_id": "..."}` | `{"status": "ok"}` |

## 🤝 Entwicklung

### Neue Komponente hinzufügen

1. **Erstelle neue Datei** in `custom_components/rust_tui/`:
   ```python
   # Beispiel: light.py
   from homeassistant.components.light import LightEntity
   from homeassistant.core import HomeAssistant
   from homeassistant.helpers.entity_platform import AddEntitiesCallback
   ```

2. **Füge zu `__init__.py` hinzu:**
   ```python
   PLATFORMS = ["button", "sensor", "switch", "light"]
   ```

3. **Implementiere Entity:**
   - Erbe von entsprechendem Entity Class
   - Implementiere `async_setup_entry`
   - Implementiere Entity Methods (z.B. `async_turn_on`, `async_turn_off`)

4. **Füge Event Handler hinzu:**
   ```python
   async def async_handle_event(self, event: dict) -> None:
       # Event Processing
   ```

### HTTP Endpoint erweitern

1. **Füge Endpoint in Rust TUI hinzu:**
   ```rust
   // In ha_tui/src/http_server.rs
   router.post("/ha-event", handle_ha_event).layer(middleware::from_fn_with_state(
       AppState, handle_http_auth
   ));
   ```

2. **Füge Event Handler in Python hinzu:**
   ```python
   # In __init__.py
   async def async_handle_event(self, event: dict) -> None:
       if event["event"] == "new_event":
           await self.async_send_event("new_event", event)
   ```

## 📄 Lizenz

- Rust TUI Bridge: MIT License
- Custom Components: MIT License

## 📞 Support

Bei Fragen oder Problemen:
- Issue erstellen im Repository
- Discord Server beitreten
- Dokumentation lesen

## 📜 Changelog

### 0.1.0 (2024-11-20)
- Initial Release
- Basic HTTP Bridge Implementation
- Last Online Sensor
- Mute Switch
- Shutdown Button
- Config Flow Integration
- Basic Error Handling

### 0.2.0 (Planned)
- [ ] Alternative Components (Light, Cover, etc.)
- [ ] Event Subscription System
- [ ] State Synchronization Improvements
- [ ] Advanced Logging
- [ ] Multi-Instance Support

### 0.3.0 (Planned)
- [ ] WebSocket Support
- [ ] Multi-Host Support
- [ ] Template Support
- [ ] Advanced Automation
- [ ] Localize UI

---

**Made with ❤️ by Iltis Developer**
