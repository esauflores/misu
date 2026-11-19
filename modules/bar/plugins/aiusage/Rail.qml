pragma ComponentBehavior: Bound

import QtQuick
import qs.services
import "../../rail"
import qs.plugins.aiusage

// One button for every AI plan; the glyph turns amber or red when any window
// is running high or critical.
RailItem {
    id: root

    card: "aiusage"
    icon: "data_usage"
    iconColor: AiUsage.worst === "critical" ? Theme.error
        : AiUsage.worst === "high" ? Qt.tint(Theme.primary, Qt.rgba(Theme.error.r, Theme.error.g, Theme.error.b, 0.55))
        : root.button.foreground
}
