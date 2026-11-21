pragma ComponentBehavior: Bound

import QtQuick
import qs.services

// misu: workspaces as a strip of dots, the shown one in the primary color.
// Click switches workspace, vertical wheel cycles. Contract 03 sec 2.3/2.4.
Item {
    id: root

    required property string edge
    required property real s

    readonly property bool horizontal: edge === "top" || edge === "bottom"
    readonly property real cross: 48 * root.s

    // Wm.dotsKey's names (a string, so the dots rebuild only when they change)
    readonly property var entries: Wm.dotsKey.split(" ")

    // Active set, keyed by name like the dots: each output's shown workspace.
    // misu: each workspace's own `active` flag (shown on its output), on a
    // screen the user sees.
    readonly property var activeIds: {
        const s = {};
        for (const w of Wm.workspaces)
            if (w.active)
                s[w.name] = true;
        return s;
    }

    implicitWidth: horizontal ? strip.implicitWidth : Math.max(cross, strip.implicitWidth)
    implicitHeight: horizontal ? Math.max(cross, strip.implicitHeight) : strip.implicitHeight

    Grid {
        id: strip
        anchors.centerIn: parent
        columns: root.horizontal ? root.entries.length : 1
        spacing: 4 * root.s

        Repeater {
            model: root.entries
            delegate: Item {
                id: pill
                required property string modelData
                readonly property bool isAi: modelData === "0"
                readonly property bool isActive: root.activeIds[pill.modelData] === true
                readonly property real dotSize: 6 * root.s
                readonly property real extent: dotSize + 2 * (root.horizontal ? 5 : 6) * root.s
                readonly property real pillCross: 32 * root.s

                Accessible.name: isAi ? "AI workspace (Super+0)" : "Workspace " + modelData
                Accessible.role: Accessible.Button
                Accessible.onPressAction: Wm.focusWorkspace(pill.modelData)

                width: root.horizontal ? extent : pillCross
                height: root.horizontal ? pillCross : extent

                Rectangle {
                    anchors.centerIn: parent
                    width: pill.dotSize
                    height: pill.dotSize
                    radius: width / 2
                    color: pill.isAi ? (pill.isActive ? Theme.error : Qt.darker(Theme.error, 1.7))
                        : pill.isActive ? Theme.primary
                        : Qt.rgba(Theme.surfaceText.r, Theme.surfaceText.g, Theme.surfaceText.b, 0.28)
                    Behavior on color {
                        enabled: !Motion.reduce
                        ColorAnimation { duration: Motion.fast }
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Wm.focusWorkspace(pill.modelData)
                }
            }
        }
    }

    // Vertical wheel: up -> previous workspace, down -> next.
    WheelHandler {
        onWheel: event => Wm.cycleWorkspace(event.angleDelta.y > 0 ? -1 : 1)
    }
}
