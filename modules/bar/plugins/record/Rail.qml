pragma ComponentBehavior: Bound

import QtQuick
import qs.services
import "../../rail"
import qs.plugins.record

// Recording rail button: a record glyph that opens the record card; while
// misu-record is recording it turns into a pulsing red dot, and a click stops
// and saves the recording.
RailItem {
    id: root

    icon: Recording.recording ? "radio_button_checked" : "screen_record"
    iconFill: Recording.recording ? 1 : 0
    iconColor: Recording.recording ? Theme.error : root.button.foreground
    onClicked: {
        if (Recording.recording)
            Recording.stop();
        else
            root.openCard("record");
    }
    SequentialAnimation on opacity {
        running: Recording.recording
        loops: Animation.Infinite
        onStopped: root.opacity = 1
        NumberAnimation { to: 0.45; duration: 900 }
        NumberAnimation { to: 1; duration: 900 }
    }
}
