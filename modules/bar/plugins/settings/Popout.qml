pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io
import "../../popouts"
import qs.services

// Settings card: invisible mode (misu-bar-mode), read from its watched state file.
PopoutBody {
    id: root

    readonly property real pad: 11 * root.s

    readonly property string stateDir: (Quickshell.env("XDG_STATE_HOME") || (Quickshell.env("HOME") + "/.local/state")) + "/rice/"
    readonly property var modes: [{ id: "visible", label: "Visible" }, { id: "invisible", label: "Invisible" }]
    property string barMode: "invisible"

    FileView {
        path: root.stateDir + "bar-mode"
        watchChanges: true
        printErrors: false
        onFileChanged: reload()
        onLoaded: root.barMode = text().trim() === "visible" ? "visible" : "invisible"
        onLoadFailed: root.barMode = "invisible"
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
            name: "Bar & popups"
            options: root.modes
            value: root.barMode
            onPicked: id => {
                root.barMode = id;
                Quickshell.execDetached(["misu-bar-mode", id]);
            }
        }
        // what the modes mean
        Text {
            x: 7 * root.s
            width: parent.width - x
            topPadding: 2 * root.s
            text: "Invisible: hidden from captures"
            color: Theme.cardInkDim
            font.family: Theme.fontPrimary
            font.pixelSize: Theme.h6 * root.s
            elide: Text.ElideRight
        }
    }
}
