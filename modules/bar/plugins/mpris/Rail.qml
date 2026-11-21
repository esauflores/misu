pragma ComponentBehavior: Bound

import QtQuick
import "../../rail"
import "../.."
import qs.plugins.mpris

// Media rail button: a music note that opens the now-playing card for the
// active MPRIS player. While it plays, the note becomes equalizer bars.
// Shown only while there is a player.
RailItem {
    id: root

    card: "mpris"
    visible: MprisPlayer.player !== null
    implicitWidth: MprisPlayer.player !== null ? root.button.implicitWidth : 0

    MaterialIcon {
        name: MprisPlayer.playing ? "graphic_eq" : "music_note"
        color: root.iconColor
        size: root.button.glyphPx
    }
}
