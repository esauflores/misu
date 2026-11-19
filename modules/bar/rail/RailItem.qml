pragma ComponentBehavior: Bound

import QtQuick

// A plugin's Rail.qml root: one RailButton that opens card `card` on a click
// (with no card set, it emits `clicked` instead; openCard opens one by name).
// RailWidget sets edge, s (its scale) and widgetId; children go into the button.
RailSlot {
    id: root

    property string card: ""
    readonly property alias button: btn
    property alias icon: btn.icon
    property alias iconColor: btn.iconColor
    property alias iconFill: btn.iconFill
    property alias iconSize: btn.iconSize
    property alias label: btn.label
    property alias labelSize: btn.labelSize
    property alias labelLineHeight: btn.labelLineHeight
    property alias interactive: btn.interactive
    property alias scrollable: btn.scrollable
    default property alias content: btn.content

    signal clicked()
    signal scrolled(int steps)

    function openCard(name) {
        root.menuRequested(name, Qt.rect(btn.x, btn.y, btn.width, btn.height));
    }

    implicitWidth: btn.implicitWidth
    implicitHeight: btn.implicitHeight

    RailButton {
        id: btn
        anchors.centerIn: parent
        edge: root.edge
        s: root.s
        onClicked: root.card !== "" ? root.openCard(root.card) : root.clicked()
        onScrolled: steps => root.scrolled(steps)
    }
}
