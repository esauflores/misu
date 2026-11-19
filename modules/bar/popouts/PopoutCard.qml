pragma ComponentBehavior: Bound

import QtQuick
import qs.services

// The reusable frame-edge card skin, factored out of the music card: the framed
// instrument tile (flat surface; Popout draws its hairline border) plus the click-swallow that
// stops a body click from falling through to the dismiss backdrop. Drop it in as
// an `anchors.fill: parent` background of a popout whose root owns the sizing;
// the grow/melt from the frame edge is owned by the shared Popout via
// FrameSurface. Every card that uses it reads and dismisses identically.
Item {
    id: root

    // The hairline border isn't drawn here: Popout draws it on the card's
    // visible edge (outlined), so it stays on the edge while the card slides
    // open or resizes.
    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusWindow
        color: Theme.surface
    }
    MouseArea { anchors.fill: parent }
}
