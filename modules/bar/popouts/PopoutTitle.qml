pragma ComponentBehavior: Bound

import QtQuick
import qs.services
import ".."

// A card's head label led by the brand seal: the plugin cards' shared title,
// uppercase in the seal's bright accent, the same on every card.
Row {
    id: title

    property string text: ""
    property real s: 1
    property color color: Theme.vermLit

    spacing: 6 * title.s

    BrandMark {
        anchors.verticalCenter: parent.verticalCenter
        size: 22 * title.s
        lineWidth: 1.5                                // lighter than the rail's 2, beside the small caps
        color: Theme.vermLit
    }
    Text {
        anchors.verticalCenter: parent.verticalCenter
        text: title.text
        color: title.color
        font.family: Theme.fontPrimary
        font.pixelSize: Theme.h5 * title.s
        font.letterSpacing: 1.6
        font.weight: Font.Medium
    }
}
