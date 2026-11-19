pragma ComponentBehavior: Bound

import QtQuick
import ".."
import qs.services

// A boxy head control shared by the card heads (scan, power, wifi toggle):
// hairline box, bone-plate while `active`, and an optional `spin` for a live
// scan. Reads the Theme directly.
Item {
    id: root

    property real s: 1
    property string glyph: ""
    property bool active: false
    property bool spin: false
    signal clicked()

    implicitWidth: 21 * root.s
    implicitHeight: 18 * root.s

    Rectangle {
        anchors.fill: parent
        radius: 3 * root.s
        color: root.active ? Theme.inverseSurface
            : (ma.pressed ? Qt.rgba(Theme.cardInk.r, Theme.cardInk.g, Theme.cardInk.b, 0.16)
            : (hh.hovered ? Qt.rgba(Theme.cardInk.r, Theme.cardInk.g, Theme.cardInk.b, 0.08) : "transparent"))
        border.width: root.active ? 0 : Theme.borderWidth
        border.color: Theme.cardLine
        Behavior on color { ColorAnimation { duration: Motion.fast } }
    }
    MaterialIcon {
        anchors.centerIn: parent
        size: 12.5 * root.s
        name: root.glyph
        color: root.active ? Theme.inverseOnSurface : Theme.cardInkDim
        RotationAnimator on rotation {
            running: root.spin
            loops: Animation.Infinite
            from: 0; to: 360; duration: 1500
        }
    }
    HoverHandler { id: hh; cursorShape: Qt.PointingHandCursor }
    MouseArea { id: ma; anchors.fill: parent; onClicked: root.clicked() }
}
