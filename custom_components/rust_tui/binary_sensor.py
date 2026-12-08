from __future__ import annotations

import logging

from homeassistant.components.binary_sensor import BinarySensorDeviceClass, BinarySensorEntity
from homeassistant.config_entries import ConfigEntry
from homeassistant.core import HomeAssistant
from homeassistant.helpers.entity_platform import AddEntitiesCallback

from .const import CONF_TUI_IP, DOMAIN

_LOGGER = logging.getLogger(__name__)


async def async_setup_entry(
    hass: HomeAssistant, entry: ConfigEntry, async_add_entities: AddEntitiesCallback
) -> None:
    """Set up heartbeat binary sensor."""
    ip = hass.data[DOMAIN][entry.entry_id]["config"][CONF_TUI_IP]
    online_sensor = RustTuiOnlineBinarySensor(ip)
    hass.data[DOMAIN][entry.entry_id]["online_sensor"] = online_sensor
    async_add_entities([online_sensor])


class RustTuiOnlineBinarySensor(BinarySensorEntity):
    """Represents daemon online/offline state from heartbeat/watchdog."""

    _attr_has_entity_name = True
    _attr_should_poll = False
    _attr_device_class = BinarySensorDeviceClass.CONNECTIVITY

    def __init__(self, ip: str) -> None:
        self._attr_name = "Online"
        self._attr_unique_id = f"rust_tui_online_{ip}"
        self._attr_icon = "mdi:lan-connect"
        self._attr_is_on = False

    def set_online(self, is_online: bool) -> None:
        if self._attr_is_on == is_online:
            return
        self._attr_is_on = is_online
        self._attr_icon = "mdi:lan-connect" if is_online else "mdi:lan-disconnect"
        if self.hass is not None:
            self.async_write_ha_state()
