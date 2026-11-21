pragma ComponentBehavior: Bound

import QtQuick
import qs.services
import "../../rail"
import qs.plugins.agent
import qs.plugins.aiusage

// The rail's AI button: the agent seat's robot (a usage glyph when wm has no
// second seat), opening the AI card. It pulses while the agent works and is
// struck through in the error color while switched off; otherwise it turns
// amber or red when any plan's window runs high or critical.
RailItem {
    id: root
    card: "ai"
    icon: Agent.present ? "smart_toy" : "data_usage"
    iconFill: Agent.busy || Agent.paused ? 1 : 0
    iconColor: Agent.paused ? Theme.error
        : Agent.busy ? Theme.primary
        : AiUsage.worst === "critical" ? Theme.error
        : AiUsage.worst === "high" ? Qt.tint(Theme.primary, Qt.rgba(Theme.error.r, Theme.error.g, Theme.error.b, 0.55))
        : root.button.foreground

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
