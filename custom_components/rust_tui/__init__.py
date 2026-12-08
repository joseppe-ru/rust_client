from __future__ import annotations

from datetime import datetime, timedelta, timezone
import logging

from homeassistant.config_entries import ConfigEntry
from homeassistant.core import Event, HomeAssistant
from homeassistant.helpers.event import async_track_time_interval

from .const import DOMAIN, HEARTBEAT_EVENT, STATUS_EVENT, HEARTBEAT_TIMEOUT_SECONDS

PLATFORMS = ["button", "sensor", "binary_sensor", "switch"]

_LOGGER = logging.getLogger(__name__)


async def async_setup_entry(hass: HomeAssistant, entry: ConfigEntry) -> bool:
    """Set up Rust TUI Bridge from a config entry."""
    hass.data.setdefault(DOMAIN, {})

    runtime: dict = {
        "config": entry.data,
        "unsub_heartbeat": None,
        "unsub_status": None,
        "unsub_watchdog": None,
        "last_online_sensor": None,
        "online_sensor": None,
        "last_seen": None,
    }
    hass.data[DOMAIN][entry.entry_id] = runtime

    def _mark_online(ts: datetime | None = None) -> None:
        ts = ts or datetime.now(timezone.utc)
        runtime["last_seen"] = ts
        last_online_sensor = runtime.get("last_online_sensor")
        online_sensor = runtime.get("online_sensor")
        if last_online_sensor is not None:
            last_online_sensor.update_last_online(ts)
        if online_sensor is not None:
            online_sensor.set_online(True)

    def _mark_offline() -> None:
        online_sensor = runtime.get("online_sensor")
        if online_sensor is not None:
            online_sensor.set_online(False)

    async def _handle_heartbeat(event: Event) -> None:
        """Update online state when the daemon reports in."""
        _ = event
        _mark_online(datetime.now(timezone.utc))

    async def _handle_status(event: Event) -> None:
        """Handle explicit status events from daemon (e.g. offline on shutdown)."""
        status = str((event.data or {}).get("status", "")).lower()
        if status == "online":
            _mark_online(datetime.now(timezone.utc))
        elif status == "offline":
            _mark_offline()
        else:
            _LOGGER.debug("Ignoring unknown rust_tui status event: %s", event.data)

    async def _watchdog(_now) -> None:
        """Mark offline if heartbeat is stale."""
        last_seen = runtime.get("last_seen")
        if last_seen is None:
            return
        if datetime.now(timezone.utc) - last_seen > timedelta(seconds=HEARTBEAT_TIMEOUT_SECONDS):
            _mark_offline()

    runtime["unsub_heartbeat"] = hass.bus.async_listen(HEARTBEAT_EVENT, _handle_heartbeat)
    runtime["unsub_status"] = hass.bus.async_listen(STATUS_EVENT, _handle_status)
    runtime["unsub_watchdog"] = async_track_time_interval(
        hass,
        _watchdog,
        timedelta(seconds=1),
    )

    await hass.config_entries.async_forward_entry_setups(entry, PLATFORMS)
    return True


async def async_unload_entry(hass: HomeAssistant, entry: ConfigEntry) -> bool:
    """Unload a config entry."""
    unload_ok = await hass.config_entries.async_unload_platforms(entry, PLATFORMS)
    if unload_ok:
        runtime = hass.data[DOMAIN].pop(entry.entry_id, None)
        if runtime:
            for key in ("unsub_heartbeat", "unsub_status", "unsub_watchdog"):
                unsub = runtime.get(key)
                if unsub:
                    unsub()
    return unload_ok
