pragma ComponentBehavior: Bound

import QtQuick
import qs.services
import "../../rail"
import "../.."
import qs.plugins.updates

// Updates rail button: an upgrade arrow over the number of pending updates
// (repos and AUR). Shown only while there are some; a click opens a terminal
// that runs paru.
RailItem {
    id: root

    visible: Updates.count > 0
    implicitWidth: Updates.count > 0 ? root.button.implicitWidth : 0
    onClicked: Updates.update()

    Column {
        spacing: 1 * root.button.glyphScale

        MaterialIcon {
            anchors.horizontalCenter: parent.horizontalCenter
            name: "upgrade"
            color: root.iconColor
            size: root.button.glyphPx
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: Updates.count > 99 ? "99+" : String(Updates.count)
            color: root.iconColor
            font {
                family: Theme.fontPrimary
                pixelSize: 10 * root.button.glyphScale
                weight: Font.DemiBold
                features: ({ "tnum": 1 })
            }
        }
    }
}
