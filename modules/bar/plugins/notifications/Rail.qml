pragma ComponentBehavior: Bound

import QtQuick
import qs.services
import "../../rail"
import qs.plugins.notifications

// Notifications rail button: a bell (struck through under Do Not Disturb) that
// opens the notifications card, with a small red dot near its top-right corner
// while there are notifications the card has not shown yet.
RailSlot {
    id: root

    widgetId: "notifications"

    implicitWidth: btn.implicitWidth
    implicitHeight: btn.implicitHeight

    RailButton {
        id: btn
        anchors.centerIn: parent
        edge: root.edge
        s: root.s
        // seen notifications leave the plain bell; only unread ones get the dot.
        icon: Notifs.dnd ? "notifications_off" : "notifications"
        onClicked: root.menuRequested("notifications", Qt.rect(btn.x, btn.y, btn.width, btn.height))
    }

    Rectangle {
        visible: Notifs.hasUnread
        width: 5 * btn.glyphScale
        height: 5 * btn.glyphScale
        radius: width / 2
        color: Theme.error
        anchors.horizontalCenter: btn.horizontalCenter
        anchors.verticalCenter: btn.verticalCenter
        anchors.horizontalCenterOffset: 5 * btn.glyphScale
        anchors.verticalCenterOffset: -5 * btn.glyphScale
    }
}
