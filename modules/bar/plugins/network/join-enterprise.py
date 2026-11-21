"""Join password-based enterprise Wi-Fi for this session via NetworkManager."""

import getpass
import json
import sys
import uuid

import gi

gi.require_version("NM", "1.0")
from gi.repository import NM, GLib


def make_profile(ssid, username, password, hidden):
    settings = {
        "connection": {
            "id": GLib.Variant("s", f"Misu enterprise {ssid}"),
            "uuid": GLib.Variant("s", str(uuid.uuid4())),
            "type": GLib.Variant("s", "802-11-wireless"),
            "autoconnect": GLib.Variant("b", False),
            "permissions": GLib.Variant("as", [f"user:{getpass.getuser()}:"]),
        },
        "802-11-wireless": {
            "ssid": GLib.Variant("ay", ssid.encode()),
            "mode": GLib.Variant("s", "infrastructure"),
            "hidden": GLib.Variant("b", hidden),
        },
        "802-11-wireless-security": {"key-mgmt": GLib.Variant("s", "wpa-eap")},
        "802-1x": {
            "eap": GLib.Variant("as", ["peap"]),
            "phase2-auth": GLib.Variant("s", "mschapv2"),
            "identity": GLib.Variant("s", username),
            "password": GLib.Variant("s", password),
        },
    }
    return NM.SimpleConnection.new_from_dbus(GLib.Variant("a{sa{sv}}", settings))


def join(ssid, username, password, bssid, hidden):
    client = NM.Client.new(None)
    devices = [d for d in client.get_devices() if isinstance(d, NM.DeviceWifi) and d.get_managed()]
    if bssid:
        target = next(((d, ap.get_path()) for d in devices for ap in d.get_access_points()
                       if (ap.get_bssid() or "").lower() == bssid.lower()), None)
        if target is None:
            raise RuntimeError("The selected Wi-Fi access point is no longer available")
        device, ap_path = target
    elif devices:
        device, ap_path = devices[0], None
    else:
        raise RuntimeError("No managed Wi-Fi device")

    loop = GLib.MainLoop()
    active = None
    error = None

    def on_state(connection, *_):
        nonlocal error
        state = connection.get_state()
        if state == NM.ActiveConnectionState.ACTIVATED:
            loop.quit()
        elif state == NM.ActiveConnectionState.DEACTIVATED:
            error = "Enterprise Wi-Fi authentication or connection failed"
            loop.quit()

    def on_started(client, result, _):
        nonlocal active, error
        try:
            active, _ = client.add_and_activate_connection2_finish(result)
        except GLib.Error as exc:
            error = exc.message
            loop.quit()
            return
        active.connect("notify::state", on_state)
        on_state(active)

    def on_timeout():
        nonlocal error
        error = "Enterprise Wi-Fi connection timed out"
        if active is not None:
            client.deactivate_connection_async(active)
        loop.quit()
        return GLib.SOURCE_REMOVE

    profile = make_profile(ssid, username, password, hidden)
    options = GLib.Variant("a{sv}", {"persist": GLib.Variant("s", "volatile")})
    client.add_and_activate_connection2(profile, device, ap_path, options, None, on_started, None)
    GLib.timeout_add_seconds(90, on_timeout)
    loop.run()
    if error:
        raise RuntimeError(error)


if __name__ == "__main__":
    try:
        join(**json.loads(sys.stdin.readline()))
    except (GLib.Error, RuntimeError) as exc:
        sys.exit(str(exc))
