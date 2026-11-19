pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import qs.services

// misu: workspaces as a strip of dots, the shown one in the primary colour.
// Click switches workspace, vertical wheel cycles. Contract 03 sec 2.3/2.4.
Item {
    id: root

    required property string edge
    required property real scale

    readonly property bool horizontal: edge === "top" || edge === "bottom"
    readonly property real cross: 48 * scale

    // Dots 1 to the highest workspace that holds windows or is shown, at
    // least five, with no gaps (on 7, 6 shows too), then the dedicated AI
    // workspace.
    readonly property int fixedCount: 5
    readonly property string _namesKey: {
        let count = root.fixedCount;
        for (const w of Wm.workspaces)
            if (w.number > count && (w.occupied || w.active || w.focused))
                count = w.number;
        const names = Array.from({ length: count }, (_, i) => i + 1);
        if (Wm.workspaces.some(w => w.number === 0))
            names.push(0);
        return names.join("\u0000");
    }
    // A string model only notifies (and rebuilds the dots) when the set of
    // names actually changes.
    readonly property var entries: _namesKey.split("\u0000")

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
        spacing: 4 * root.scale

        Repeater {
            model: root.entries
            delegate: Item {
                id: pill
                required property string modelData
                readonly property bool isAi: modelData === "0"
                readonly property bool isActive: root.activeIds[pill.modelData] === true
                readonly property real dotSize: 6 * root.scale
                readonly property real extent: dotSize + 2 * (root.horizontal ? 5 : 6) * root.scale
                readonly property real pillCross: 32 * root.scale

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
