pragma ComponentBehavior: Bound

import QtQuick
import "../../rail"

// Settings rail button: a cog, last in the rail, that opens the settings card.
Item {
    id: root

    property string edge: "right"
    property real scale: 1
    property string widgetId: "settings"
    signal menuRequested(string id, rect ownerRect)

    implicitWidth: btn.implicitWidth
    implicitHeight: btn.implicitHeight

    RailButton {
        id: btn
        anchors.centerIn: parent
        edge: root.edge
        scale: root.scale
        icon: "settings"
        onClicked: root.menuRequested("settings", Qt.rect(btn.x, btn.y, btn.width, btn.height))
    }
}
