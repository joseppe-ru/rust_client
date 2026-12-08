# ha_tui - Home Assistant TUI Client

> Async Rust TUI Application für Home Assistant mit Sci-Fi Theme

## 📋 Überblick

Das `ha_tui` Modul ist eine asynchrone Rust-Anwendung, die als Text-Benutzeroberfläche (TUI) für Home Assistant dient. Die Anwendung ermöglicht die Echtzeit-Überwachung und Fernsteuerung von Home Assistant Entities über eine interaktive Terminal-Oberfläche mit futuristischem Sci-Fi Design.

## 🏗️ Architektur

```
┌─────────────────────────────────────────────────────────────┐
│                    TUI Application Layer                    │
│                   (tui_app/mod.rs & tui_app.rs)             │
│  ┌─────────────────────────────────────────────────────┐   │
│  │  Ratatui: UI Rendering & Layout                    │   │
│  │  Crossterm: Terminal Event Handling                │   │
│  │  Axum: Interne HTTP Server (optional)              │   │
│  └─────────────────────────────────────────────────────┘   │
│                           │                                 │
│                   MPSC Channels (InterCom)                  │
│  ┌─────────────────────────────────────────────────────┐   │
│  │  UserMsg: TUI → HA-Client (Aktionen)               │   │
│  │  HaCliMsg: HA-Client → TUI (Daten & Events)        │   │
│  └─────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
                           │                                 │
                           │ Unix Socket (Postcard Codec)    │
                           ▼                                 │
┌─────────────────────────────────────────────────────────────┐
│                    HA-Client Layer                          │
│                   (ha_client/mod.rs & ha_cli.rs)            │
│  ┌─────────────────────────────────────────────────────┐   │
│  │  reqwest: Home Assistant API Client                │   │
│  │  HA CLI: home assistant.cli (local execution)      │   │
│  │  Event Bus: HA Event Listener                      │   │
│  └─────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
```

### Inter-Process Communication (InterCom Pattern)

Das Modul implementiert ein **Inter-Process Communication (IPC)** Pattern über Unix Domain Sockets:

```
┌─────────────┐       UserMsg       ┌─────────────┐
│   TUI       │ ──────────────────▶ │  HA-Client  │
│  App Layer  │ ◀────────────────── │  HA Layer   │
│             │   HaCliMsg          │             │
└─────────────┘                      └─────────────┘
```

**Warum IPC?**
- Trennung von UI-Logik und Business-Logik
- Skalierbarkeit (TUI und HA-Client können separat laufen)
- Robustheit (ein Prozess kann neu gestartet werden)
- Testbarkeit (einzelne Komponenten unabhängig testbar)

## 📁 Module Struktur

```
ha_tui/src/
├── lib.rs           # Module Exposition & Public API
├── models.rs        # Message & Data Modelle
├── ha_client/       # Home Assistant Client Layer
│   ├── mod.rs       # HA-Client Modul Exposition
│   ├── ha_cli.rs    # HA API & CLI Client Implementation
│   ├── listener.rs  # HA Event Listener & Event Bus
│   └── socket_cli.rs# Unix Socket Communication
└── tui_app/         # TUI User Interface Layer
    ├── mod.rs       # TUI Modul Exposition & InterCom
    ├── tui_app.rs   # UI Rendering & Event Handling
    └── intercom.rs  # IPC Channel Management
```

## 🔧 Komponenten

### 1. models.rs - Message Modelle

Definiert die Datenstrukturen für die Kommunikation zwischen TUI und HA-Client:

#### SocketMessage
Binärseralisierte Nachrichten für Unix Socket Kommunikation (Postcard Format):

```rust
enum SocketMessage {
    HaData(HaCliMsg),   // Daten vom HA-Client
    UserAction(UserMsg) // Aktionen vom TUI
}
```

#### UserMsg (TUI → HA)
Befehle vom TUI an den HA-Client:

| Variant | Beschreibung |
|---------|-------------|
| `READY` | TUI ist initialisiert und bereit |
| `RELOAD` | Dashboard neu laden |
| `TERMINATE` | TUI beenden |
| `RESET` | Zustand zurücksetzen |
| `DEBUG` | Debug-Informationen anfordern |

#### HaCliMsg (HA → TUI)
Nachrichten vom HA-Client an das TUI:

| Variant | Beschreibung |
|---------|-------------|
| `DATA(CliMsg)` | Home Assistant Daten |
| `DEBUG(String)` | Debug-Informationen |
| `PACEHOLDER` | Platzhalter für Event-Bus |

#### CliMsg
Home Assistant Datenstruktur:

```rust
struct CliMsg {
    entitys: Vec<String>,    // Liste aller Entities
    debug_data: String,      // Debug-Informationen
    dashboard: Dashboard,     // Typ des Dashboards
}

enum Dashboard {
    Dashboard_SciFi,  // Standard Sci-Fi Theme
    Dashboard2,       // Alternative (TODO)
}
```

#### HaEntity
Home Assistant Entity Modell:

```rust
pub struct HaEntity {
    pub entity_id: String,
    pub state: String,
    pub attributes: Value,
    pub last_changed: String,
    pub last_reported: Option<String>,
    pub last_updated: String,
    pub context: Value,
}
```

### 2. ha_client/ - HA Client Layer

#### ha_cli.rs - HA API & CLI Client

Verbindet mit Home Assistant über zwei Wege:

**HTTP API (reqwest):**
- Abfrage von Entity Daten
- Live Entities Stream via WebSocket
- Authorization über Access Token

**Local CLI (home assistant.cli):**
- Lokale Ausführung von HA CLI Befehlen
- `ha core config show` - Konfiguration
- `ha states info --format=json` - Entity Daten
- `ha states --available` - Entity Liste

```rust
pub struct HAClient {
    from_tui: Sender<UserMsg>,           // Channel zu TUI
    from_daemon: Sender<UserMsg>,        // Channel zu Daemon
    socket: UnixStream,                   // Unix Socket Verbindung
    event_listener: Option<HaListener>,   // Event Listener
}
```

**Hauptfunktionen:**
- `run_ha_cli()` - HA-Client Starten
- `connect_socket()` - Unix Socket verbinden
- `send_command()` - Befehl an HA senden
- `receive_data()` - Daten von HA empfangen
- `event_listener()` - HA Events abhören

#### listener.rs - HA Event Listener

Abhört Home Assistant Events über Event Bus:

```rust
pub struct HaEvent {
    event_type: EventType,
    event_data: EventData,
}

enum EventType {
    State,
    CallService,
    StateEvent,
    // ...
}
```

**Verwendet `home_assistant.event_bus_listen`** für:
- `state` - State Changes
- `call_service` - Service Calls
- `state_event` - Allgemeine State Events

**Event Handling:**
- Events werden serialisiert und über Socket gesendet
- TUI aktualisiert sich automatisch auf Events
- Event Bus verhindert Datenverlust bei schnellen Events

#### socket_cli.rs - Unix Socket Communication

Implementiert serielle Unix Socket Kommunikation:

```rust
pub struct SocketCodec {
    // Postcard Codec für binäre Serialisation
}

async fn socket_loop() {
    // Read/Write Loop
    // Postcard Serialize/Deserialize
}
```

**Socket Features:**
- Postcard Format für binäre Serialisation (kompakter als JSON)
- Tokio Unix Stream für cross-platform Support
- Error handling mit color-eyre
- Auto-Reconnect bei Verbindungsabbruch

### 3. tui_app/ - TUI User Interface Layer

#### tui_app.rs - UI Rendering & Event Handling

Implementiert die Sci-Fi Theme UI mit Ratatui:

**Layout Struktur:**
```
┌──────────────────────────────────────────────┐
│  ╔═══════════════╗  ╔═══════════════╗       │
│  ║  DASHBOARD    ║  ║  DEBUG PANEL   ║       │
│  ╚═══════════════╝  ╚═══════════════╝       │
│  ┌─────────────┐  ┌─────────────┐           │
│  │  SENSORS    │  │  CONTROLS   │           │
│  ├─────────────┤  ├─────────────┤           │
│  │ Sensor 1    │  │ [Button 1]  │           │
│  │ Sensor 2    │  │ [Button 2]  │           │
│  └─────────────┘  └─────────────┘           │
│  ┌─────────────┐                             │
│  │  STATISTICS │                             │
│  └─────────────┘                             │
└──────────────────────────────────────────────┘
```

**Layout Constraints:**
```rust
const RECT_COUNTS: [usize; 7] = [3, 1, 1, 0, 1, 2, 2];
const RECT_WIDTH: u16 = 5;
const RECT_HEIGHT: u16 = 2;
```

**UI Komponenten:**
- **Dashboard Panel**: Übersicht aller Entities
- **Sensor Panel**: Liste der Sensor Entities mit Werten
- **Control Panel**: Interaktive Buttons für Switches
- **Debug Panel**: Debug-Informationen und Logs
- **Statistics**: Statistische Daten

**Sci-Fi Theme Features:**
- Neon-Akzente (Cyan, Magenta, Lime)
- Futuristische Borders (Rounded, Double)
- Dark Background mit Glow-Effekten
- Monospace Fonts (JetBrains Mono)

**Event Handling:**
```rust
impl TuiApp {
    pub fn handle_event(&mut self, event: Event) -> Result<()>
}
```

Gestützte Events:
| Key | Action |
|-----|--------|
| `q` | Quit |
| `r` | Reload |
| `↑`/`↓` | Navigation |
| `Enter` | Auswahl |
| `f` | Fullscreen |
| `d` | Debug Panel toggle |

#### mod.rs - InterCom & TUI Coordination

Koordiniert die Kommunikation zwischen TUI und HA-Client:

```rust
pub struct TuiApp {
    user_tx: Sender<UserMsg>,     // Channel zu HA-Client
    cli_rx: Receiver<CliMsg>,      // Channel von HA-Client
    // ... State
}
```

**Hauptfunktionen:**
- `run_tui()` - TUI Hauptloop
- `handle_user_input()` - Benutzereingaben verarbeiten
- `update_view()` - UI aktualisieren
- `handle_messages()` - Nachrichten von HA-Client verarbeiten

**InterCom Loop:**
```rust
async fn run_intercom() {
    let (user_tx, user_rx) = mpsc::channel::<UserMsg>(100);
    let (cli_tx, cli_rx) = mpsc::channel::<CliMsg>(100);
    
    // TUI Thread
    let _tui_handle = spawn(async move {
        run_tui(user_tx, cli_rx).await
    });
    
    // HA-Client Thread
    let _ha_handle = spawn(async move {
        run_ha_client(user_rx, cli_tx).await
    });
}
```

## 🎨 Features

### Build Features

| Feature | Beschreibung | Default |
|---------|-------------|---------|
| `tui` | TUI Binär (Standard) | ✅ |
| `daemon` | Daemon Binär | ❌ |
| `ha-client` | HA-Client Binär | ❌ |

### Start Optionen

```bash
# TUI Mode (Standard)
cargo run --bin tui --features tui

# Daemon Mode
cargo run --bin tui --features daemon

# HA-Client separat
cargo run --bin ha-client

# Debug Mode
RUST_LOG=debug cargo run --bin tui
```

## 🔧 Konfiguration

### Environment Variables

| Variable | Beschreibung | Default |
|----------|-------------|---------|
| `HA_SOCKET` | Unix Socket Pfad | `/run/home-assistant/socket` |
| `RUST_LOG` | Log Level | `info` |
| `HA_TOKEN` | Home Assistant Access Token | - |

### Log Levels

```bash
# Trace (debugste)
RUST_LOG=trace cargo run

# Debug
RUST_LOG=debug cargo run

# Info (Standard)
RUST_LOG=info cargo run

# Warn
RUST_LOG=warn cargo run
```

### Daemon Konfiguration

```bash
# Systemd Service
sudo cp ha_tui/ha_tui.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable ha_tui
sudo systemctl start ha_tui
```

## 📦 Dependencies

### Core Dependencies

| Crate | Version | Purpose |
|-------|---------|---------|
| **tokio** | 1.x | Async Runtime (Full Feature Set) |
| **ratatui** | 0.29.0 | TUI Rendering Framework |
| **crossterm** | 0.29.0 | Cross-platform Terminal Abstraction |
| **serde** | 1.0.x | Serialisation/Desserialisation |
| **serde_json** | 1.0.x | JSON Handling |

### Network & Communication

| Crate | Version | Purpose |
|-------|---------|---------|
| **reqwest** | 0.12.22 | HTTP Client (JSON Support) |
| **postcard** | 1.1.3 | Binäre Serialisation (Socket) |
| **tokio-util** | 0.7.18 | Tokio Utilities (Codec, Channels) |
| **futures** | 0.3.31 | Future & Stream Support |

### Time & Date

| Crate | Version | Purpose |
|-------|---------|---------|
| **chrono** | 0.4.41 | Time Handling (Serde Feature) |
| **time** | 0.3.44 | Modern Time API |

### Error Handling & Logging

| Crate | Version | Purpose |
|-------|---------|---------|
| **color-eyre** | 0.6.5 | Enhanced Error Handling |
| **log** | 0.4.33 | Logging Framework |
| **env_logger** | 0.11.10 | Environment-based Logger |

### Optional Dependencies

| Crate | Version | Purpose |
|-------|---------|---------|
| **axum** | 0.8.9 | Web Framework (HTTP Server) |

## 🧪 Testing

### Unit Tests

```bash
# Alle Tests
cargo test

# Spezifische Test
cargo test --lib models::test

# Integration Tests
cargo test --features tui
```

### Manual Testing

1. **Starte Home Assistant**
2. **Starte HA-Client separat:**
   ```bash
   cargo run --bin ha-client
   ```
3. **Verbinde TUI:**
   - Setze `HA_SOCKET` Variable
   - Starte `cargo run --bin tui --features tui`
4. **Teste Interaktionen:**
   - Navigation durch Entities
   - Switch Control
   - Reload Function
   - Debug Panel

## 🐛 Debugging

### Debug Logs

```bash
# Debug Logs
RUST_LOG=debug cargo run --bin tui

# Trace Logs (debugste)
RUST_LOG=trace cargo run --bin tui

# Mit Backtrace bei Crashes
RUST_BACKTRACE=1 cargo run
```

### Socket Debugging

```bash
# Socket Kommunikation anzeigen
RUST_LOG=socket=debug cargo run

# HA-Client Logs
RUST_LOG=ha_client=trace cargo run
```

### TUI Rendering Debug

```bash
# Layout Debug
RUST_LOG=tui_app=debug cargo run

# Event Debug
RUST_LOG=crossterm=debug cargo run
```

## 📝 Message Protocol

### Socket Message Format (Postcard)

Postcard Format für binäre Serialisation:

```rust
enum SocketMessage {
    HaData(HaCliMsg),   // Daten vom HA-Client
    UserAction(UserMsg) // Aktionen vom TUI
}
```

**Vorteile von Postcard:**
- Kompakter als JSON
- Plattformunabhängig
- Binär für schnelle I/O
- Serde-kompatibel

### UserMsg (TUI → HA)

```rust
enum UserMsg {
    READY,       // TUI ist bereit
    RELOAD,      // Dashboard neu laden
    TERMINATE,   // TUI beenden
    RESET,       // Zustand zurücksetzen
    DEBUG,       // Debug-Informationen
}
```

### HaCliMsg (HA → TUI)

```rust
enum HaCliMsg {
    DATA(CliMsg),   // Home Assistant Daten
    DEBUG(String),  // Debug-Informationen
    PACEHOLDER,     // Platzhalter für Event-Bus
}
```

### CliMsg Structure

```rust
struct CliMsg {
    entitys: Vec<String>,    // Liste aller Entities
    debug_data: String,      // Debug-Informationen
    dashboard: Dashboard,     // Dashboard Typ
}
```

### Entity Daten Format

```rust
pub struct HaEntity {
    pub entity_id: String,      // Einzigartige Entity ID
    pub state: String,          // Current State
    pub attributes: Value,      // Entity Attributes
    pub last_changed: String,   // Last Change Time
    pub last_reported: Option<String>, // Last Reported
    pub last_updated: String,   // Last Updated Time
    pub context: Value,         // Entity Context
}
```

## 🤝 Entwicklung

### Projekt Setup

```bash
# Clone Repository
git clone <repo-url>
cd rust_client

# Build ha_tui
cd ha_tui
cargo build

# Run Tests
cargo test
```

### Neue Features hinzufügen

1. **TUI Component:**
   - Erstelle Datei in `ha_tui/src/tui_app/`
   - Füge zu `ha_tui/src/tui_app/mod.rs` hinzu
   - Importiere in `tui_app.rs`

2. **HA Client Component:**
   - Erstelle Datei in `ha_tui/src/ha_client/`
   - Füge zu `ha_tui/src/ha_client/mod.rs` hinzu
   - Importiere in entsprechenden Modulen

3. **Message Model:**
   - Erstelle in `ha_tui/src/models.rs`
   - Füge zu `SocketMessage` Enum hinzu
   - Handle in `tui_app` und `ha_client`

4. **Dependencies:**
   - Füge zu `ha_tui/Cargo.toml` hinzu
   - Importiere in `ha_tui/src/lib.rs`

### Code Style

- Rustfmt: `cargo fmt`
- Clippy: `cargo clippy`
- Type Annotations: Immer explizit
- Error Handling: `color-eyre` mit Context

### CI/CD

```bash
# Nix Build
cd ..
nix build

# Test
cargo test
```

## 📄 Lizenz

- ha_tui: MIT License
- Custom Components: MIT License

## 📞 Support

Bei Fragen oder Problemen:
- Issue erstellen im Repository
- Discord Server beitreten
- Dokumentation lesen

## 📜 Changelog

### 0.1.0 (2024-11-20)
- Initial Release
- TUI mit Sci-Fi Theme
- HA Client Integration
- Custom Components (Sensor, Switch)
- Unix Socket Kommunikation
- Daemon Mode
- Inter-Process Communication (InterCom)

### 0.2.0 (Planned)
- [ ] Alternative Dashboard Theme
- [ ] Entity Filtering
- [ ] Advanced Statistics
- [ ] Multi-HA Support

### 0.3.0 (Planned)
- [ ] Mobile TUI Support
- [ ] Web Dashboard
- [ ] Plugin System
- [ ] Advanced Automation

---

**Made with ❤️ by Iltis Developer**
