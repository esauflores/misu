pragma ComponentBehavior: Bound

import QtQuick
import "../../rail"
import "../.."
import qs.services

// The Misu brand mark, opening the settings and session card.
RailItem {
    id: root

    card: "quicksettings"
    // Larger than the other rail icons, so the drawn mark's detail shows.
    iconSize: 24

    // Sized off the button's glyph box, so the mark tracks the rail's scale
    // instead of shrinking with a thin bar on its own.
    Item {
        width: root.button.glyphPx
        height: root.button.glyphPx
        BrandMark {
            anchors.centerIn: parent
            size: root.button.glyphPx
            color: Theme.surfaceText
        }
    }
}
