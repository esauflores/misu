pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io
import "../../popouts"
import "../.."
import qs.services

// Settings card (the rail's cog): the capture modes, whether the bar
// (Super+Shift+H too) and the notification and volume/brightness popups show
// in screenshots, screen shares and recordings (misu-bar-mode). Each mode is
// read from misu-bar-mode's state file, watched, so a switch by key shows
// here too.
Item {
    id: root

    property real s: 1
    property bool open: false
    signal requestClose()

    readonly property real pad: 11 * root.s
    readonly property color inkDim: Theme.inkOn(Theme.effectiveSurface, Theme.surfaceVariantText, 3.0)

    readonly property string stateDir: (Quickshell.env("XDG_STATE_HOME") || (Quickshell.env("HOME") + "/.local/state")) + "/rice/"
    readonly property var modes: [{ id: "visible", label: "Visible" }, { id: "invisible", label: "Invisible" }]
    property string barMode: "invisible"
    property string notifMode: "invisible"

    FileView {
        path: root.stateDir + "bar-mode"
        watchChanges: true
        printErrors: false
        onFileChanged: reload()
        onLoaded: root.barMode = text().trim() === "visible" ? "visible" : "invisible"
        onLoadFailed: root.barMode = "invisible"
    }
    FileView {
        path: root.stateDir + "notifications-mode"
        watchChanges: true
        printErrors: false
        onFileChanged: reload()
        onLoaded: root.notifMode = text().trim() === "visible" ? "visible" : "invisible"
        onLoadFailed: root.notifMode = "invisible"
    }

    implicitWidth: 260 * root.s
    implicitHeight: content.implicitHeight + root.pad * 2

    PopoutCard { anchors.fill: parent }

    Column {
        id: content
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: root.pad
        spacing: 4 * root.s

        PopoutTitle {
            text: "SETTINGS"
            s: root.s
            bottomPadding: 4 * root.s
        }

        PopoutSetting {
            width: parent.width
            s: root.s
            name: "Bar"
            options: root.modes
            value: root.barMode
            onPicked: id => {
                root.barMode = id;
                Quickshell.execDetached(["misu-bar-mode", id]);
            }
        }
        PopoutSetting {
            width: parent.width
            s: root.s
            name: "Notifications"
            options: root.modes
            value: root.notifMode
            onPicked: id => {
                root.notifMode = id;
                Quickshell.execDetached(["misu-bar-mode", "notifications", id]);
            }
        }
        // what the modes mean, once for both rows
        Text {
            x: 7 * root.s
            width: parent.width - x
            topPadding: 2 * root.s
            text: "Visible: shows in screenshots and shares"
            color: root.inkDim
            font.family: Theme.fontPrimary
            font.pixelSize: Theme.h6 * root.s
            elide: Text.ElideRight
        }
    }
}
