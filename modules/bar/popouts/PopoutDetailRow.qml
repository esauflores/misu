pragma ComponentBehavior: Bound

import QtQuick
import qs.services

// A detail line shared by the "!" panels: a dim label with a right-aligned
// value, or -- with `toggle` -- a boxy switch. The caller sets `width`.
Item {
    id: root

    property real s: 1
    property string label: ""
    property string value: ""
    property bool toggle: false
    property bool on: false
    property real size: Theme.h6   // a Theme size, before scaling
    signal toggled()

    implicitHeight: (root.size + 9) * root.s

    Text {
        anchors.left: parent.left
        anchors.verticalCenter: parent.verticalCenter
        text: (root.label)
        color: Theme.cardInkDim
        font.family: Theme.fontPrimary
        font.pixelSize: root.size * root.s
    }
    Text {
        visible: !root.toggle
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        text: root.value
        color: Theme.cardInk
        font.family: Theme.fontPrimary
        font.pixelSize: root.size * root.s
        elide: Text.ElideLeft
        width: Math.min(implicitWidth, root.width * 0.6)
        horizontalAlignment: Text.AlignRight
    }
    Rectangle {
        visible: root.toggle
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        width: 26 * root.s
        height: 14 * root.s
        radius: 3 * root.s
        color: root.on ? Theme.inverseSurface : "transparent"
        border.width: root.on ? 0 : Theme.borderWidth
        border.color: Theme.cardLine
        Rectangle {
            width: 9 * root.s
            height: width
            radius: 2 * root.s
            color: root.on ? Theme.inverseOnSurface : Theme.cardInkDim
            anchors.verticalCenter: parent.verticalCenter
            x: root.on ? parent.width - width - 2.5 * root.s : 2.5 * root.s
            Behavior on x { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
        }
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.toggled() }
    }
}
