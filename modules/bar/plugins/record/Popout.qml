pragma ComponentBehavior: Bound

import QtQuick
import "../../popouts"
import "../.."
import qs.services

// Record card (Super+Shift+R), flat like the network and Bluetooth cards: a
// labelled row each for what misu-record records (the screen, without the bar
// while it's invisible, or a region dragged out after the card closes) and
// the sound (none, the microphone or the computer's audio), a hairline, then
// one row that starts it (Enter does too). While it records, the settings
// give way to the time and the row stops and saves it to
// ~/Videos/Recordings; so do Super+Shift+R and the rail's red dot. Takes the
// keyboard while open (keyboard: "exclusive" in index.js), for Enter and Esc.
Item {
    id: root

    property real s: 1
    property bool open: false
    signal requestClose()

    readonly property real pad: 11 * root.s
    readonly property color ink: Theme.ink(Theme.effectiveSurface)
    readonly property color inkDim: Theme.inkOn(Theme.effectiveSurface, Theme.surfaceVariantText, 3.0)
    readonly property color line: Qt.rgba(root.ink.r, root.ink.g, root.ink.b, 0.14)

    readonly property var areas: [
        { id: "screen", label: "Screen" },
        { id: "region", label: "Region" }
    ]
    readonly property var sounds: [
        { id: "none", label: "None" },
        { id: "mic", label: "Mic" },
        { id: "computer", label: "Computer" }
    ]

    function go() {
        root.requestClose();
        if (Recording.recording) Recording.stop();
        else Recording.start();
    }
    function clock(secs) {
        const m = Math.floor(secs / 60), sec = secs % 60;
        return m + ":" + (sec < 10 ? "0" : "") + sec;
    }

    onOpenChanged: if (root.open) {
        Recording.refresh();
        Qt.callLater(() => keys.forceActiveFocus());
    }

    implicitWidth: 260 * root.s
    implicitHeight: content.implicitHeight + root.pad * 2

    PopoutCard { anchors.fill: parent }

    Item {
        id: keys
        focus: true
        Keys.onReturnPressed: root.go()
        Keys.onEnterPressed: root.go()
    }

    Column {
        id: content
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: root.pad
        spacing: 4 * root.s

        PopoutTitle {
            text: "RECORD"
            s: root.s
            bottomPadding: 4 * root.s
        }

        PopoutSetting {
            width: parent.width
            s: root.s
            visible: !Recording.recording
            name: "Record"
            options: root.areas
            value: Recording.area
            onPicked: id => Recording.setArea(id)
        }
        // what Region does, shown only while it's picked
        Text {
            visible: !Recording.recording && Recording.area === "region"
            x: 7 * root.s
            width: parent.width - x
            text: "Drag out the area after you start"
            color: root.inkDim
            font.family: Theme.fontPrimary
            font.pixelSize: Theme.h6 * root.s
            elide: Text.ElideRight
        }
        PopoutSetting {
            width: parent.width
            s: root.s
            visible: !Recording.recording
            name: "Sound"
            options: root.sounds
            value: Recording.audio
            onPicked: id => Recording.setAudio(id)
        }

        // recording: the time so far, in place of the settings
        Item {
            visible: Recording.recording
            width: parent.width
            height: 28 * root.s
            Rectangle {
                id: dot
                anchors.left: parent.left
                anchors.leftMargin: 9 * root.s
                anchors.verticalCenter: parent.verticalCenter
                width: 6 * root.s
                height: width
                radius: width / 2
                color: Theme.error
                SequentialAnimation on opacity {
                    running: Recording.recording
                    loops: Animation.Infinite
                    NumberAnimation { to: 0.3; duration: 700 }
                    NumberAnimation { to: 1; duration: 700 }
                }
            }
            Text {
                anchors.left: dot.right
                anchors.leftMargin: 8 * root.s
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                text: "Recording · " + root.clock(Recording.elapsed)
                color: root.ink
                font.family: Theme.fontPrimary
                font.pixelSize: Theme.h5 * root.s
                elide: Text.ElideRight
            }
        }

        Rectangle {
            width: parent.width
            height: 1
            color: root.line
        }

        // start / stop, with the key that does the same
        Item {
            width: parent.width
            height: 30 * root.s
            Rectangle {
                anchors.fill: parent
                radius: 3 * root.s
                color: goTap.pressed ? Qt.rgba(root.ink.r, root.ink.g, root.ink.b, 0.16)
                    : (goHover.hovered ? Qt.rgba(root.ink.r, root.ink.g, root.ink.b, 0.08) : "transparent")
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }
            MaterialIcon {
                id: goIcon
                anchors.left: parent.left
                anchors.leftMargin: 7 * root.s
                anchors.verticalCenter: parent.verticalCenter
                size: 16 * root.s
                name: Recording.recording ? "stop" : "radio_button_checked"
                color: Recording.recording ? root.ink : Theme.error
            }
            Text {
                anchors.left: goIcon.right
                anchors.leftMargin: 7 * root.s
                anchors.verticalCenter: parent.verticalCenter
                text: Recording.recording ? "Stop and save" : "Start recording"
                color: root.ink
                font.family: Theme.fontPrimary
                font.pixelSize: Theme.h5 * root.s
            }
            Text {
                anchors.right: parent.right
                anchors.rightMargin: 8 * root.s
                anchors.verticalCenter: parent.verticalCenter
                text: Recording.recording ? "⇧ Super R" : "↵"
                color: root.inkDim
                font.family: Theme.fontPrimary
                font.pixelSize: Theme.h6 * root.s
            }
            HoverHandler { id: goHover; cursorShape: Qt.PointingHandCursor }
            MouseArea { id: goTap; anchors.fill: parent; onClicked: root.go() }
        }
    }
}
