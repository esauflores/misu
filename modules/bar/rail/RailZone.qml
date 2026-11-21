pragma ComponentBehavior: Bound

import QtQuick

// One zone of the rail, which splits into thirds: a start zone hugs the top
// of the first, an end zone the bottom of the last, and a center zone is
// centered on the middle one (the rail's midpoint), sliding only as far as it
// must to clear a neighbor grown into it. Widgets center on the rail's width.
Item {
    id: root

    required property var ids
    required property string align   // "start" | "center" | "end"
    property real spacing: 0
    property Component delegate: null
    // start/end zone heights, fed to the center zone only
    property real leadExtent: 0
    property real tailExtent: 0

    implicitWidth: column.implicitWidth
    implicitHeight: column.implicitHeight

    // The center zone's top: on the midpoint, clamped between its neighbors
    // (the lead wins when there is no room for both).
    function centerY(h) {
        const mid = (root.height - h) / 2;
        const lo = root.leadExtent > 0 ? root.leadExtent + root.spacing : 0;
        const hi = root.height - h - (root.tailExtent > 0 ? root.tailExtent + root.spacing : 0);
        return Math.max(lo, Math.min(mid, hi));
    }

    Column {
        id: column
        spacing: root.spacing
        anchors.horizontalCenter: parent.horizontalCenter
        y: root.align === "start" ? 0
            : root.align === "end" ? root.height - height
            : root.centerY(height)

        Repeater {
            model: root.ids
            Loader {
                required property string modelData
                anchors.horizontalCenter: parent ? parent.horizontalCenter : undefined
                active: root.delegate !== null
                sourceComponent: root.delegate
                onLoaded: if (item) (item as RailWidget).widgetId = modelData
            }
        }
    }
}
