pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.SystemTray
import qs.services

// System tray, from Quickshell's StatusNotifier host. The root self-hides while
// there are no items; a toggle button reveals/collapses the item strip. Left
// click activates the item (or opens its menu when it only has one, or is an
// Ayatana indicator, which can't be activated); right click opens the item's own menu as a card out of the rail
// (plugins/traymenu).
//
// Design: 4px rhythm gaps between cells, hover wash (on-surface 8%),
// press dip (scale 0.88 + opacity 0.72), smooth color behavior. The
// reveal strip sits behind a sumi-edged container (frameBorder outline).
Item {
    id: root

    required property string edge
    required property real s

    readonly property var items: SystemTray.items ? SystemTray.items.values.filter(item => !!item) : []
    readonly property bool horizontal: edge === "top" || edge === "bottom"
    readonly property real cross: 48 * root.s
    property bool revealed: false

    readonly property bool selfShown: items.length > 0
    visible: selfShown
    implicitWidth: selfShown ? (horizontal ? line.implicitWidth : cross) : 0
    implicitHeight: selfShown ? (horizontal ? cross : line.implicitHeight) : 0

    function itemSource(it) {
        return it.icon && String(it.icon).length > 0 ? it.icon : Quickshell.iconPath("application-x-executable");
    }

    // Ids of the items that are Ayatana indicators (libappindicator: Steam,
    // Electron apps). They have no Activate, only their menu, but don't say
    // so (no ItemIsMenu), and Quickshell doesn't expose their D-Bus path,
    // which does: /org/ayatana/NotificationItem/<id>. Read from the watcher
    // whenever the items change.
    property var menuOnly: ({})
    onItemsChanged: indicators.running = true
    Component.onCompleted: indicators.running = true
    Process {
        id: indicators
        command: ["busctl", "--user", "--json=short", "get-property", "org.kde.StatusNotifierWatcher",
            "/StatusNotifierWatcher", "org.kde.StatusNotifierWatcher", "RegisteredStatusNotifierItems"]
        stdout: StdioCollector {
            onStreamFinished: {
                const ids = {};
                try {
                    for (const entry of JSON.parse(this.text).data) {
                        const m = /\/org\/ayatana\/NotificationItem\/(.+)$/.exec(entry);
                        if (m) ids[m[1]] = true;
                    }
                } catch (e) {}
                root.menuOnly = ids;
            }
        }
    }
    // An item's id as libappindicator puts it in its path (non-alphanumerics
    // become underscores).
    function isMenuOnly(it) {
        return it.onlyMenu || !!root.menuOnly[String(it.id).replace(/[^A-Za-z0-9]/g, "_")];
    }

    // Open card `id` beside `ownerRect` (in this item's coordinates);
    // RailWidget passes it on to the frame.
    signal menuRequested(string id, rect ownerRect)

    // The item's own menu, as the traymenu card beside its cell; a click
    // while it is open closes it.
    function openMenu(it, cell) {
        if (!it.hasMenu) return;
        const p = cell.mapToItem(root, 0, 0);
        ShellState.trayMenu = it.menu;
        ShellState.trayTitle = it.tooltipTitle || it.title || it.id || "";
        root.menuRequested("traymenu", Qt.rect(p.x, p.y, cell.width, cell.height));
    }

    Grid {
        id: line
        anchors.centerIn: parent
        columns: root.horizontal ? 2 : 1

        RailButton {
            edge: root.edge
            s: root.s
            icon: "widgets"
            onClicked: root.revealed = !root.revealed
        }

        Item {
            property real revealLength: root.revealed
                ? (root.horizontal ? strip.implicitWidth : strip.implicitHeight) + 2 : 0
            clip: true
            width: root.horizontal ? revealLength : root.cross
            height: root.horizontal ? root.cross : revealLength
            Behavior on revealLength {
                NumberAnimation {
                    duration: Motion.barReveal
                    easing.type: Motion.barRevealCurve
                }
            }

            Rectangle {
                anchors.fill: strip
                anchors.margins: -2 * root.s
                color: "transparent"
                border.width: root.revealed ? 1 : 0
                border.color: Qt.rgba(Theme.outline.r, Theme.outline.g, Theme.outline.b, 0.28)
            }

            Grid {
                id: strip
                anchors.centerIn: parent
                columns: root.horizontal ? Math.max(1, root.items.length) : 1
                spacing: 4 * root.s
                Repeater { model: root.items; delegate: itemComp }
            }
        }
    }

    Component {
        id: itemComp
        Item {
            id: cell
            required property var modelData

            // Along-bar slot: minimum 36px; icon (iconSm=16) + 20px pad = 36px exact.
            // Using iconSm keeps tray icons compact relative to dock/status icons.
            readonly property real iconPx: Theme.iconSm * root.s
            readonly property real along: 36 * root.s
            width: root.horizontal ? along : root.cross
            height: root.horizontal ? root.cross : along

            // Smooth hover wash
            Rectangle {
                anchors.fill: parent
                anchors.margins: 2 * root.s
                radius: 0  // misu: square, not rounded
                color: area.containsMouse
                    ? Qt.rgba(Theme.surfaceText.r, Theme.surfaceText.g, Theme.surfaceText.b,
                              area.pressed ? 0.14 : 0.08)
                    : "transparent"
                Behavior on color {
                    ColorAnimation { duration: Motion.fast; easing.type: Motion.easeStandard }
                }
            }

            Image {
                anchors.centerIn: parent
                width: cell.iconPx
                height: cell.iconPx
                sourceSize.width: width
                sourceSize.height: height
                smooth: true
                asynchronous: true
                source: root.itemSource(cell.modelData)
                // Press dip: slight scale-down on click for tactile feel.
                scale: area.pressed ? 0.82 : 1.0
                Behavior on scale {
                    NumberAnimation { duration: 80; easing.type: Easing.OutCubic }
                }
                opacity: area.pressed ? 0.72 : 1.0
                Behavior on opacity {
                    NumberAnimation { duration: 80; easing.type: Easing.OutCubic }
                }
            }

            MouseArea {
                id: area
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: event => {
                    const it = cell.modelData;
                    if (event.button === Qt.LeftButton && !root.isMenuOnly(it))
                        it.activate();
                    else
                        root.openMenu(it, cell);
                }
            }
        }
    }
}
