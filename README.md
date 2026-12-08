# Iltis

> Custom Integration für meine RUST-TUI für Home Assistant

## 📖 Beschreibung

**Iltis** ist ein TUI (Text User Interface) Client, der als Brücke zwischen einem lokalen PC und Home Assistant dient. Die Anwendung ermöglicht vollständige Kontrolle über Home Assistant - von der Überwachung von Sensoren bis zum Herunterfahren des Systems.

Das Projekt besteht aus zwei Hauptkomponenten:
- **ha_tui**: Ein Rust-basierter TUI-Client mit Sci-Fi Theme
- **custom_components/rust_tui**: Home Assistant Custom Components für die Integration

## 🏗️ Architektur

```
┌─────────────────────────────────────────────────────────────┐
│                      TUI Application                        │
│              (ha_tui / tui_app/mod.rs)                      │
│  ┌─────────────────────────────────────────────────────┐   │
│  │  Ratatui UI Rendering                              │   │
│  │  crossterm Event Handling                          │   │
│  └─────────────────────────────────────────────────────┘   │
│                           │                                 │
│                        InterCom (MPSC)                     │
│  ┌─────────────────────────────────────────────────────┐   │
│  │  UserMsg Channel (TUI → HA-Client)                 │   │
│  │  HaCliMsg Channel (HA-Client → TUI)               │   │
│  └─────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
                           │
                           │ Unix Socket Kommunikation
                           │ (socket_cli/mod.rs)
                           ▼
┌─────────────────────────────────────────────────────────────┐
│                   HA-Client Process                         │
│              (ha_tui / ha_client/mod.rs)                    │
│  ┌─────────────────────────────────────────────────────┐   │
│  │  reqwest API Client                                │   │
│  │  HA Event Listener (Event Bus)                     │   │
│  │  HA CLI Commands (home assistant.cli)             │   │
│  └─────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
```

### Kommunikationsfluss

1. **TUI → InterCom → HA-Client**: Benutzereingaben aus dem TUI werden über einen MPSC-Channel an den HA-Client gesendet
2. **HA-Client → InterCom → TUI**: Home Assistant Events und Daten werden zurück an das TUI gemeldet
3. **InterCom**: Middleware, die die Nachrichten zwischen TUI und HA-Client routet und serialisiert (Postcard Format für Unix Socket)

## 📁 Projektstruktur

```
rust_client/
├── README.md                      # Dieses Dokument
├── flake.nix                      # Nix Build Configuration
├── install.sh                     # Installations-Skript
├── uninstall.sh                   # Deinstallations-Skript
├── ha_tui/                        # TUI Client Application
│   ├── Cargo.toml                # Rust Dependencies
│   ├── main.rs                   # Main Entry Point
│   └── src/
│       ├── lib.rs                # Module Exposition
│       ├── models.rs             # Message Modelle (SocketMessage, CliMsg, UserMsg)
│       ├── bin/
│       │   └── tui.rs            # TUI Binäreinstiegspunkt
│       ├── ha_client/            # HA-Client Modul
│       │   ├── mod.rs
│       │   ├── ha_cli.rs         # HA API & CLI Client
│       │   ├── listener.rs       # HA Event Listener
│       │   └── socket_cli.rs     # Unix Socket Kommunikation
│       └── tui_app/              # TUI Anwendung
│           ├── mod.rs
│           ├── tui_app.rs        # UI Rendering & Event Handling
│           └── intercom.rs       # Inter-Process Communication
│
└── custom_components/             # Home Assistant Custom Components
    └── rust_tui/                  # HA Integration
        ├── manifest.json          # Integration Manifest
        ├── const.py               # Konstanten
        ├── __init__.py           # Hauptmodul
        ├── config_flow.py        # Configuration Flow
        ├── sensor.py             # Sensor Component
        └── switch.py             # Switch Component
```

## 🎨 Features

### ha_tui (Rust TUI Client)

- **Sci-Fi Theme**: Futuristisches Design mit Neon-Akzenten
- **Dashboard**: Übersichtliche Darstellung aller Home Assistant Entities
- **Echtzeit-Updates**: Live-Sync von Home Assistant Events
- **Interaktive Kontrolle**: Steuerung von Switches, Lichtern und anderen Entities
- **Daemon Mode**: Als Hintergrunddienst laufen
- **TUI Mode**: Interaktive Benutzeroberfläche

### Custom Components

- **Sensor**: Monitoring von Home Assistant Entities
- **Switch**: Fernsteuerung von Switches über TUI Befehle
- **Config Flow**: Einfache Installation über HA UI

## 🛠️ Installation

### Voraussetzung

- Rust (1.75+)
- Home Assistant (2024.x+)
- Unix Socket Zugriff zu HA

### Build

```bash
cd ha_tui
cargo build --release
```

### Installieren

```bash
./install.sh
```

### Deinstallieren

```bash
./uninstall.sh
```

## 🚀 Usage

### TUI starten

```bash
cargo run --bin tui --features tui
```

### Daemon starten

```bash
cargo run --bin tui --features daemon
```

### HA-Client separat starten

```bash
cargo run --bin ha-client
```

## 🔧 Konfiguration

### Unix Socket Pfad

Die Socket-Verbindungsadresse wird über Environment Variable gesetzt:

```bash
export HA_SOCKET=/run/home-assistant/socket
```

### Log Level

```bash
RUST_LOG=info cargo run --bin tui
```

Mögliche Log Levels: `trace`, `debug`, `info`, `warn`, `error`

## 📦 Dependencies

### ha_tui

- **ratatui**: TUI Rendering Framework
- **crossterm**: Cross-platform Terminal Abstraction
- **tokio**: Async Runtime
- **reqwest**: HTTP Client für HA API
- **serde/serde_json**: Serialisation
- **postcard**: Binär Serialisation für Socket
- **axum**: Web Framework (für interne Server)
- **chrono**: Time Handling
- **color-eyre**: Enhanced Error Handling

### Custom Components

- Python 3.10+
- Home Assistant Core

## 🧪 Testing

```bash
# Unit Tests
cargo test

# Integration Tests (manuell)
# Starte HA und TUI separat, verbinde per Socket
```

## 🐛 Debugging

```bash
# Mit Debug Logs
RUST_LOG=debug cargo run --bin tui

# Mit Trace Logs
RUST_LOG=trace cargo run --bin tui

# Mit Colorful Errors
RUST_BACKTRACE=1 cargo run
```

## 📝 Message Protocol

### Socket Message Format (Postcard)

```rust
enum SocketMessage {
    HaData(HaCliMsg),   // Daten vom HA-Client
    UserAction(UserMsg) // Aktionen vom TUI
}
```

### UserMsg (TUI → HA)

- `READY`: TUI ist bereit
- `RELOAD`: Dashboard neu laden
- `TERMINATE`: TUI beenden
- `RESET`: Zustand zurücksetzen
- `DEBUG`: Debug-Informationen anfordern

### HaCliMsg (HA → TUI)

```rust
enum HaCliMsg {
    DATA(CliMsg),   // Home Assistant Daten
    DEBUG(String),  // Debug-Informationen
    PACEHOLDER,     // Platzhalter für Event-Bus
}
```

### CliMsg

```rust
struct CliMsg {
    entitys: Vec<String>,    // Liste der Entities
    debug_data: String,      // Debug-Informationen
    dashboard: Dashboard,     // Dashboard Typ
}

enum Dashboard {
    Dashboard_SciFi,  // Standard Sci-Fi Theme
    Dashboard2,       // Alternative (TODO)
}
```

## 🤝 Entwicklung

### Clone & Setup

```bash
git clone <repo-url>
cd rust_client
cd ha_tui
cargo build
```

### Neue Features

1. Erstelle neue Module in `ha_tui/src/`
2. Füge zu `ha_tui/src/lib.rs` hinzu
3. Update `ha_tui/Cargo.toml` mit Dependencies
4. Füge zu `custom_components/rust_tui/` hinzu (falls HA Integration)
5. Commit & Push

## 📄 Lizenzen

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

---

**Made with ❤️ by Iltis Developer**
