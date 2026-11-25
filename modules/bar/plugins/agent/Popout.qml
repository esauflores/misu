pragma ComponentBehavior: Bound

import QtQuick
import "../../popouts"
import "../.."
import qs.services
import qs.plugins.agent

// Agent card, flat like the record card: its title with the switch for the
// agent's seat beside it (On, or Off: wm refuses everything the agent asks of
// its seat), a line saying what it is doing, a hairline, then one row that
// shows its workspace (Super+0). Mouse only: wm takes the switch only from a click.
PopoutBody {
    id: root

    readonly property real pad: 11 * root.s

    readonly property var states: [
        { id: "on", label: "On" },
        { id: "off", label: "Off" }
    ]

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

        // the head: the title, and the switch on its right
        Item {
            width: parent.width
            height: Math.max(title.implicitHeight, toggle.implicitHeight) + 4 * root.s
            PopoutTitle {
                id: title
                anchors.left: parent.left
                anchors.top: parent.top
                text: "AGENT"
                s: root.s
            }
            PopoutSetting {
                id: toggle
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.verticalCenter: title.verticalCenter
                s: root.s
                options: root.states
                value: Agent.paused ? "off" : "on"
                onPicked: id => Agent.setOn(id === "on")
            }
        }

        // what it is doing, a dot pulsing while it works
        Item {
            width: parent.width
            height: 24 * root.s
            Rectangle {
                id: dot
                anchors.left: parent.left
                anchors.leftMargin: 9 * root.s
                anchors.verticalCenter: parent.verticalCenter
                width: 6 * root.s
                height: width
                radius: width / 2
                color: Agent.paused ? Theme.error : Agent.busy ? Theme.primary : Theme.cardInkDim
                SequentialAnimation on opacity {
                    running: Agent.busy && !Agent.paused && !Config.reduceMotion
                    loops: Animation.Infinite
                    onStopped: dot.opacity = 1
                    NumberAnimation { to: 0.3; duration: 700 }
                    NumberAnimation { to: 1; duration: 700 }
                }
            }
            Text {
                anchors.left: dot.right
                anchors.leftMargin: 8 * root.s
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                text: Agent.paused ? "Off · its commands are refused" : Agent.busy ? "Working · using its apps" : "Idle · waiting for its next task"
                color: Agent.paused ? Theme.cardInk : Theme.cardInkDim
                font.family: Theme.fontPrimary
                font.pixelSize: Theme.h6 * root.s
                elide: Text.ElideRight
            }
        }

        Rectangle {
            width: parent.width
            height: 1
            color: Theme.cardLine
        }

        // its workspace, with the key that does the same
        Item {
            width: parent.width
            height: 30 * root.s
            Rectangle {
                anchors.fill: parent
                radius: 3 * root.s
                color: showTap.pressed ? Qt.rgba(Theme.cardInk.r, Theme.cardInk.g, Theme.cardInk.b, 0.16)
                    : (showHover.hovered ? Qt.rgba(Theme.cardInk.r, Theme.cardInk.g, Theme.cardInk.b, 0.08) : "transparent")
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }
            MaterialIcon {
                id: showIcon
                anchors.left: parent.left
                anchors.leftMargin: 7 * root.s
                anchors.verticalCenter: parent.verticalCenter
                size: 16 * root.s
                name: "smart_toy"
                color: Theme.cardInk
            }
            Text {
                anchors.left: showIcon.right
                anchors.leftMargin: 7 * root.s
                anchors.verticalCenter: parent.verticalCenter
                text: "Show its workspace"
                color: Theme.cardInk
                font.family: Theme.fontPrimary
                font.pixelSize: Theme.h5 * root.s
            }
            Text {
                anchors.right: parent.right
                anchors.rightMargin: 8 * root.s
                anchors.verticalCenter: parent.verticalCenter
                text: "Super 0"
                color: Theme.cardInkDim
                font.family: Theme.fontPrimary
                font.pixelSize: Theme.h6 * root.s
            }
            HoverHandler { id: showHover; cursorShape: Qt.PointingHandCursor }
            MouseArea {
                id: showTap
                anchors.fill: parent
                onClicked: {
                    root.requestClose();
                    Wm.focusWorkspace(0);
                }
            }
        }
    }
}
