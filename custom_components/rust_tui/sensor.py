from __future__ import annotations

from datetime import datetime
import logging

from homeassistant.components.sensor import SensorDeviceClass, SensorEntity
from homeassistant.config_entries import ConfigEntry
from homeassistant.core import HomeAssistant
from homeassistant.helpers.entity_platform import AddEntitiesCallback

from .const import CONF_TUI_IP, DOMAIN

_LOGGER = logging.getLogger(__name__)


async def async_setup_entry(
    hass: HomeAssistant, entry: ConfigEntry, async_add_entities: AddEntitiesCallback
) -> None:
    """Set up heartbeat timestamp sensor."""
    ip = hass.data[DOMAIN][entry.entry_id]["config"][CONF_TUI_IP]
    last_online_sensor = RustTuiLastOnlineSensor(ip)
    hass.data[DOMAIN][entry.entry_id]["last_online_sensor"] = last_online_sensor
    async_add_entities([last_online_sensor])


class RustTuiLastOnlineSensor(SensorEntity):
    """Shows when the daemon last sent a heartbeat to Home Assistant."""

    _attr_has_entity_name = True
    _attr_should_poll = False
    _attr_device_class = SensorDeviceClass.TIMESTAMP

    def __init__(self, ip: str) -> None:
        self._attr_name = "Zuletzt Online"
        self._attr_unique_id = f"rust_tui_last_online_{ip}"
        self._attr_icon = "mdi:clock-check-outline"
        self._attr_native_value: datetime | None = None

    def update_last_online(self, new_time: datetime) -> None:
        """Update timestamp from heartbeat/status handling."""
        self._attr_native_value = new_time
        if self.hass is not None:
            self.async_write_ha_state()
