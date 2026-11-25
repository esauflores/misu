pragma ComponentBehavior: Bound

import QtQuick
import "../../rail"
import "../.."
import qs.plugins.mpris

// Media rail button: a music note that opens the now-playing card for the
// active MPRIS player ("Nothing playing" without one). While it plays, the
// note becomes equalizer bars. Always shown.
RailItem {
    id: root

    card: "mpris"

    MaterialIcon {
        name: MprisPlayer.playing ? "graphic_eq" : "music_note"
        color: root.iconColor
        size: root.button.glyphPx
    }
}
