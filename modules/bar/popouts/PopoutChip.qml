pragma ComponentBehavior: Bound

import QtQuick
import ".."
import qs.services

// A hairline chip shared by the popout cards. `act` makes it a tappable,
// hoverable control; `on` fills it to a bone plate for the selected state (an
// active power profile, the current codec). Reads the Theme directly so every
// card's chips match without threading colors through.
Item {
    id: root

    property real s: 1
    property string label: ""
    property string glyph: ""
    property bool act: false
    property bool on: false
    signal clicked()

    implicitHeight: 18 * root.s
    implicitWidth: rowc.implicitWidth + 11 * root.s

    Rectangle {
        anchors.fill: parent
        radius: 3 * root.s
        color: root.on ? Theme.inverseSurface
            : (root.act && ma.pressed ? Qt.rgba(Theme.cardInk.r, Theme.cardInk.g, Theme.cardInk.b, 0.16)
            : (root.act && hh.hovered ? Qt.rgba(Theme.cardInk.r, Theme.cardInk.g, Theme.cardInk.b, 0.10) : "transparent"))
        border.width: root.on ? 0 : Theme.borderWidth
        border.color: Theme.cardLine
        Behavior on color { ColorAnimation { duration: Motion.fast } }
    }
    Row {
        id: rowc
        anchors.centerIn: parent
        spacing: 3 * root.s
        MaterialIcon {
            visible: root.glyph.length > 0
            anchors.verticalCenter: parent.verticalCenter
            size: 9 * root.s
            name: root.glyph
            color: root.on ? Theme.inverseOnSurface : Theme.cardInkDim
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: (root.label)
            color: root.on ? Theme.inverseOnSurface : Theme.cardInk
            font.family: Theme.fontPrimary
            font.pixelSize: Theme.h6 * root.s
        }
    }
    HoverHandler { id: hh; enabled: root.act; cursorShape: Qt.PointingHandCursor }
    MouseArea { id: ma; anchors.fill: parent; enabled: root.act; onClicked: root.clicked() }
}
