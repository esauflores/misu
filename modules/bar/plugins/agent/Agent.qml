pragma Singleton
pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io
import qs.services

// The agents' seats (seat 1 and up) for the rail's robot and the agent card, from
// `wm msg subscribe` (services/Wm): whether it is there, switched off, and
// working (busy from each command wm counts for it until a few quiet
// seconds later). `setOn` switches it with wm's `pause`, which wm takes only
// from the bar's own process right after a real click on the bar: so it runs
// as a child Process here, never detached, and no command an agent sends can
// do the same. Its switch is every agent seat's: wm pauses them together.
Singleton {
    id: root

    readonly property var seat: Wm.wmSeats[1] || null
    readonly property bool present: root.seat !== null
    readonly property bool paused: root.seat?.paused === true
    // Every agent seat's work, so the robot pulses while any of them works.
    readonly property real commands: Object.keys(Wm.wmSeats).filter(id => +id >= 1)
        .reduce((sum, id) => sum + (Wm.wmSeats[id]?.commands ?? 0), 0)
    property bool busy: false

    function setOn(on) {
        if (on === !root.paused || toggle.running) return;
        toggle.command = ["wm", "msg", "seat", "0", "pause", "1", on ? "off" : "on"];
        toggle.running = true;
    }

    onCommandsChanged: if (root.commands > 0) { root.busy = true; quiet.restart(); }
    Timer {
        id: quiet
        interval: 3000
        onTriggered: root.busy = false
    }

    Process { id: toggle }
}
