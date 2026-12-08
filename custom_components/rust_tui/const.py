DOMAIN = "rust_tui"
CONF_TUI_IP = "tui_ip"
CONF_TUI_PORT = "tui_port"

# Heartbeat settings
HEARTBEAT_EVENT = "rust_tui_heartbeat"
STATUS_EVENT = "rust_tui_status"
HEARTBEAT_INTERVAL_SECONDS = 5
HEARTBEAT_TIMEOUT_SECONDS = 15  # watchdog timeout (a bit longer than interval)

# Daemon event names (POSTed to /ha-event)
EVENT_SHUTDOWN = "shutdown"
EVENT_SCRIPT_ON = "script_on"
EVENT_SCRIPT_OFF = "script_off"
