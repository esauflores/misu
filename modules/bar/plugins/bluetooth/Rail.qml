pragma ComponentBehavior: Bound

import QtQuick
import Quickshell.Bluetooth
import "../../rail"

// Bluetooth rail button: adapter state as the glyph; opens the bluetooth card.
RailItem {
    id: root

    card: "bluetooth"
    icon: root.glyph()

    function glyph() {
        const a = Bluetooth.defaultAdapter;
        if (!a)
            return "bluetooth_disabled";
        if (!a.enabled)
            return "bluetooth_disabled";
        return a.devices.values.some(d => d.connected) ? "bluetooth_connected" : "bluetooth";
    }
}
