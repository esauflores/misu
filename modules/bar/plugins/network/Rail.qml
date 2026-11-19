pragma ComponentBehavior: Bound

import QtQuick
import "../../rail"
import qs.plugins.network

// Network rail button: wired, wifi strength (>75 excellent, >50 good, >25 ok,
// >0 weak) or the radio state; opens the network card.
RailItem {
    id: root

    card: "network"
    icon: root.glyph()

    function glyph() {
        if (Network.kind === "ethernet")
            return "lan";
        if (Network.kind === "wifi") {
            const s = Network.level * 100;
            return s > 75 ? "network_wifi" : s > 50 ? "network_wifi_3_bar"
                : s > 25 ? "network_wifi_2_bar" : s > 0 ? "network_wifi_1_bar" : "signal_wifi_0_bar";
        }
        return Network.wifiRadio ? "signal_wifi_statusbar_not_connected" : "wifi_off";
    }
}
