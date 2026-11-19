import QtQuick
import QtQuick.Controls
import qs.services

// The cards' scroll bar: a thin pill in the card's right padding, shown only
// while there is more to scroll. A list card (launcher, clipboard, wallpaper,
// keys) attaches it to its list (`ScrollBar.vertical: bar`) and sets `view`,
// so it runs beside the list:
//   PopoutScrollBar { id: bar; s: root.s; view: list }
// Without `view` it runs the height of its parent, inset at both ends:
// FrameSurface's, on a card taller than the screen allows.
ScrollBar {
    id: bar

    property real s: 1
    property Item view

    orientation: Qt.Vertical
    policy: bar.size < 1 ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
    padding: 0
    // the card's right padding, level with the view
    x: bar.parent ? bar.parent.width - bar.width - 4 * bar.s : 0
    // beside the view, which sits in a column inside the card (the bar's
    // parent); else the parent's height, inset at both ends
    y: bar.view && bar.view.parent ? bar.view.parent.y + bar.view.y : 8 * bar.s
    height: bar.view ? bar.view.height : (bar.parent ? bar.parent.height - 16 * bar.s : 0)

    contentItem: Rectangle {
        implicitWidth: 4 * bar.s
        radius: width / 2
        color: Theme.outline
        opacity: bar.active ? 0.9 : 0.45
        Behavior on opacity { NumberAnimation { duration: Motion.effects } }
    }
}
