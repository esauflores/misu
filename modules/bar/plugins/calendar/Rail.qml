pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import "../../rail"
import qs.plugins.calendar

// The rail clock: a SystemClock ticks the readout, HH:mm on one line on a
// horizontal bar, hour over minute on a vertical one. A click opens the
// calendar card.
RailItem {
    id: root

    readonly property bool horizontal: root.edge === "top" || root.edge === "bottom"

    card: "calendar"
    label: root.timeText()
    labelSize: 13
    labelLineHeight: 17.2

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
}
