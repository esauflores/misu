pragma ComponentBehavior: Bound

import QtQuick
import qs.services
import "../../rail"

// Recording rail button: a record glyph that opens the record card; while
// misu-record is recording it turns into a pulsing red dot, and a click stops
// and saves the recording.
Item {
    id: root

    property string edge: "right"
    property real scale: 1
    property string widgetId: "record"
    signal menuRequested(string id, rect ownerRect)

    implicitWidth: btn.implicitWidth
    implicitHeight: btn.implicitHeight

    RailButton {
        id: btn
        anchors.centerIn: parent
        edge: root.edge
        scale: root.scale
        icon: Recording.recording ? "radio_button_checked" : "screen_record"
        iconFill: Recording.recording ? 1 : 0
        iconColor: Recording.recording ? Theme.error : btn.foreground
        opacity: 1
        onClicked: {
            if (Recording.recording)
                Recording.stop();
            else
                root.menuRequested("record", Qt.rect(btn.x, btn.y, btn.width, btn.height));
        }
        SequentialAnimation on opacity {
            running: Recording.recording
            loops: Animation.Infinite
            onStopped: btn.opacity = 1
            NumberAnimation { to: 0.45; duration: 900 }
            NumberAnimation { to: 1; duration: 900 }
        }
    }
}
