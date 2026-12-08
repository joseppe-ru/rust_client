import logging

import aiohttp
from homeassistant.components.button import ButtonEntity
from homeassistant.config_entries import ConfigEntry
from homeassistant.core import HomeAssistant
from homeassistant.helpers.entity_platform import AddEntitiesCallback

from .const import CONF_TUI_IP, CONF_TUI_PORT, DOMAIN, EVENT_SCRIPT_OFF, EVENT_SCRIPT_ON, EVENT_SHUTDOWN

_LOGGER = logging.getLogger(__name__)


async def async_setup_entry(
    hass: HomeAssistant, entry: ConfigEntry, async_add_entities: AddEntitiesCallback
) -> None:
    """Set up Rust TUI control buttons."""
    config_data = hass.data[DOMAIN][entry.entry_id]["config"]
    tui_ip = config_data[CONF_TUI_IP]
    tui_port = config_data[CONF_TUI_PORT]

    async_add_entities(
        [
            RustTuiActionButton(
                ip=tui_ip,
                port=tui_port,
                name="Shutdown",
                unique_suffix="shut",  # keep legacy unique_id (rust_tui_shut_...) for existing HA entity
                icon="mdi:power",
                event_name=EVENT_SHUTDOWN,
            ),
            RustTuiActionButton(
                ip=tui_ip,
                port=tui_port,
                name="Script Start",
                unique_suffix="script_start",
                icon="mdi:play-circle-outline",
                event_name=EVENT_SCRIPT_ON,
            ),
            RustTuiActionButton(
                ip=tui_ip,
                port=tui_port,
                name="Script Stop",
                unique_suffix="script_stop",
                icon="mdi:stop-circle-outline",
                event_name=EVENT_SCRIPT_OFF,
            ),
        ]
    )


class RustTuiActionButton(ButtonEntity):
    """Generic button that sends a named event to the Rust daemon."""

    def __init__(self, ip: str, port: int, name: str, unique_suffix: str, icon: str, event_name: str):
        self._ip = ip
        self._port = port
        self._event_name = event_name
        self._attr_name = name
        self._attr_unique_id = f"rust_tui_{unique_suffix}_{ip}_{port}"
        self._attr_icon = icon

    async def async_press(self) -> None:
        """Send configured event to daemon webhook."""
        url = f"http://{self._ip}:{self._port}/ha-event"
        payload = {"event": self._event_name, "entity_id": self.entity_id}
        _LOGGER.info("Sende Event '%s' an Rust daemon: %s", self._event_name, url)

        async with aiohttp.ClientSession() as session:
            try:
                async with session.post(url, json=payload, timeout=5) as response:
                    if response.status != 200:
                        _LOGGER.warning("Daemon antwortete mit Status %s für Event %s", response.status, self._event_name)
            except Exception as e:
                _LOGGER.error("Fehler beim Senden von Event %s an Daemon: %s", self._event_name, e)
