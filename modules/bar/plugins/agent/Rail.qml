pragma ComponentBehavior: Bound

import QtQuick
import qs.services
import "../../rail"
import qs.plugins.agent

// The agent's seat (seat 1) as a robot that opens the agent card (the switch
// is there). It pulses while the agent works; switched off, it is struck
// through in the error color. Hidden when wm has no second seat.
RailItem {
    id: root

    card: "agent"
    visible: Agent.present
    implicitWidth: Agent.present ? root.button.implicitWidth : 0
    icon: "smart_toy"
    iconFill: Agent.busy || Agent.paused ? 1 : 0
    iconColor: Agent.paused ? Theme.error : Agent.busy ? Theme.primary : root.button.foreground

    // Struck through while off; inside the glyph's box, which sizes the
    // button.
    Rectangle {
        visible: Agent.paused
        y: (root.button.glyphPx - height) / 2
        width: root.button.glyphPx
        height: Math.max(2, 2 * root.s)
        radius: height / 2
        rotation: -45
        color: Theme.error
    }

    SequentialAnimation on opacity {
        running: Agent.busy && !Agent.paused && !Config.reduceMotion
        loops: Animation.Infinite
        onStopped: root.opacity = 1
        NumberAnimation { to: 0.45; duration: 700 }
        NumberAnimation { to: 1; duration: 700 }
    }
}
