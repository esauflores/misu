pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import qs.services
import "../../rail"
import qs.plugins.calendar
import qs.plugins.notifications

// The rail clock: a SystemClock ticks the readout, HH:mm on one line on a
// horizontal bar, hour over minute on a vertical one. A click opens the
// today card (calendar and notifications); a small red dot near its corner
// while there are notifications that card has not shown yet, a dim one under
// Do Not Disturb.
RailSlot {
    id: root

    readonly property bool horizontal: root.edge === "top" || root.edge === "bottom"

    implicitWidth: btn.implicitWidth
    implicitHeight: btn.implicitHeight

    SystemClock {
        id: clock
        precision: SystemClock.Minutes
    }

    function timeText() {
        const d = clock.date;
        if (root.horizontal)
            return TimeFormat.format(d);
        const hhmm = TimeFormat.digits(d);
        return hhmm.slice(0, 2) + "\n" + hhmm.slice(2);
    }

    RailButton {
        id: btn
        anchors.centerIn: parent
        edge: root.edge
        s: root.s
        label: root.timeText()
        labelSize: 13
        labelLineHeight: 17.2
        onClicked: root.menuRequested("today", Qt.rect(btn.x, btn.y, btn.width, btn.height))
    }

    Rectangle {
        visible: Notifs.hasUnread || Notifs.dnd
        width: 5 * btn.glyphScale
        height: width
        radius: width / 2
        color: Notifs.hasUnread ? Theme.error : Theme.surfaceVariantText
        x: btn.x + btn.width - width - 4 * btn.glyphScale
        y: btn.y + 4 * btn.glyphScale
    }
}
