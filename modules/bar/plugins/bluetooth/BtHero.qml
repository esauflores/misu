pragma ComponentBehavior: Bound

import QtQuick
import Quickshell.Bluetooth
import Quickshell.Io
import "../../popouts"
import "../.."
import qs.services
import qs.plugins.audio
import qs.plugins.bluetooth

// The focused device as a compact instrument row: a boxed class glyph, the name
// and one status line, then a battery gauge and -- for the active audio
// sink -- the live codec, an A2DP<->headset flip and a volume bar. The primary
// action reads the device's own state. A "!" opens a detail block with the rest
// (address, state, trust, wake, connection age, capabilities, forget). Built on
// the shared popout kit so it matches the other cards.
Item {
    id: root

    property real s: 1
    property var device: null
    property bool busy: false

    signal primaryActed()
    signal forgetActed()

    readonly property bool present: root.device !== null
    readonly property bool connected: root.present && root.device.connected
    readonly property bool pairing: root.present && root.device.pairing
    readonly property bool connecting: root.present && (root.busy || root.pairing
        || root.device.state === BluetoothDeviceState.Connecting)
    readonly property bool disconnecting: root.present && root.device.state === BluetoothDeviceState.Disconnecting
    readonly property bool paired: root.present && (root.device.paired || root.device.bonded)
    readonly property int battery: BtLink.batteryLevel(root.device)
    readonly property bool lowBattery: root.battery >= 0 && root.battery <= 20

    readonly property var sinkDev: (Audio.sinkIsBluez && Audio.sink) ? Audio.btDeviceFor(Audio.sink) : null
    readonly property bool isCurrentSink: root.present && root.sinkDev
        && ((root.sinkDev.address || "") + "").toUpperCase() === ((root.device.address || "") + "").toUpperCase()
    readonly property bool audioCapable: {
        const ic = (root.present && root.device.icon ? String(root.device.icon) : "").toLowerCase();
        return ic.indexOf("audio") >= 0 || ic.indexOf("headset") >= 0
            || ic.indexOf("headphone") >= 0 || ic.indexOf("speaker") >= 0;
    }
    function sinkNodeFor(d) {
        if (!d)
            return null;
        const mac = ((d.address || "") + "").toUpperCase();
        const outs = Audio.outputs;
        for (let i = 0; i < outs.length; i++)
            if (Audio.isBluez(outs[i]) && Audio.btMac(outs[i]).toUpperCase() === mac)
                return outs[i];
        return null;
    }

    property bool detailOpen: false
    onDeviceChanged: { root.detailOpen = false; root.caps = ""; }

    implicitWidth: parent ? parent.width : 240 * root.s
    implicitHeight: col.implicitHeight

    property string caps: ""
    Process {
        id: infoProc
        stdout: StdioCollector { onStreamFinished: root.caps = this.text }
    }
    onDetailOpenChanged: {
        if (root.detailOpen && root.present) {
            infoProc.command = ["bluetoothctl", "info", root.device.address];
            infoProc.running = false;
            infoProc.running = true;
        }
    }
    readonly property var capChips: {
        const t = root.caps;
        if (!t.length)
            return [];
        const out = [];
        if (t.indexOf("Audio Sink") >= 0 || t.indexOf("Advanced Audio") >= 0)
            out.push({ g: "speaker", l: "Audio" });
        if (t.indexOf("Handsfree") >= 0 || t.indexOf("Headset") >= 0)
            out.push({ g: "mic", l: "Mic" });
        if (t.indexOf("A/V Remote Control") >= 0)
            out.push({ g: "play_arrow", l: "Media" });
        if (t.indexOf("Human Interface Device") >= 0)
            out.push({ g: "keyboard", l: "Input" });
        return out;
    }

    Column {
        id: col
        width: parent.width
        spacing: 12 * root.s

        // identity: boxed glyph, name + status, detail toggle.
        Item {
            width: parent.width
            height: 38 * root.s

            Rectangle {
                id: iconTile
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                width: 38 * root.s
                height: width
                radius: 4 * root.s
                color: Qt.rgba(Theme.cardInk.r, Theme.cardInk.g, Theme.cardInk.b, 0.05)
                border.width: Theme.borderWidth
                border.color: Theme.cardLine
                MaterialIcon {
                    anchors.centerIn: parent
                    size: 19 * root.s
                    name: BtLink.glyphFor(root.device)
                    color: root.connected ? Theme.cardInk : Theme.cardInkDim
                    opacity: root.connecting ? 0.55 : 1
                    SequentialAnimation on opacity {
                        running: root.connecting
                        loops: Animation.Infinite
                        NumberAnimation { from: 0.35; to: 0.9; duration: 620; easing.type: Easing.InOutQuad }
                        NumberAnimation { from: 0.9; to: 0.35; duration: 620; easing.type: Easing.InOutQuad }
                    }
                }
            }

            Rectangle {
                id: infoBtn
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                width: 24 * root.s
                height: width
                radius: 4 * root.s
                color: root.detailOpen ? Theme.inverseSurface
                    : (infoTap.pressed ? Qt.rgba(Theme.cardInk.r, Theme.cardInk.g, Theme.cardInk.b, 0.16)
                    : (infoHover.hovered ? Qt.rgba(Theme.cardInk.r, Theme.cardInk.g, Theme.cardInk.b, 0.08) : "transparent"))
                border.width: root.detailOpen ? 0 : Theme.borderWidth
                border.color: Theme.cardLine
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                MaterialIcon {
                    anchors.centerIn: parent
                    size: 14 * root.s
                    name: "info"
                    color: root.detailOpen ? Theme.inverseOnSurface : Theme.cardInkDim
                }
                HoverHandler { id: infoHover; cursorShape: Qt.PointingHandCursor }
                MouseArea { id: infoTap; anchors.fill: parent; onClicked: root.detailOpen = !root.detailOpen }
            }

            Column {
                anchors.left: iconTile.right
                anchors.leftMargin: 12 * root.s
                anchors.right: infoBtn.left
                anchors.rightMargin: 10 * root.s
                anchors.verticalCenter: parent.verticalCenter
                spacing: 3 * root.s
                Text {
                    width: parent.width
                    text: BtLink.label(root.device)
                    color: Theme.cardInk
                    font.family: Theme.fontPrimary
                    font.pixelSize: Theme.h4 * root.s
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                }
                Text {
                    width: parent.width
                    text: {
                        if (root.disconnecting) return "Disconnecting…";
                        if (root.pairing) return "Pairing…";
                        if (root.connecting) return "Connecting…";
                        if (root.connected) {
                            const age = BtLink.durationText(BtLink.durationFor(root.device ? root.device.address : ""));
                            return age.length ? "Connected · %1".arg(age) : "Connected";
                        }
                        if (root.paired) return "Paired";
                        return "Not paired";
                    }
                    color: Theme.cardInkDim
                    font.family: Theme.fontPrimary
                    font.pixelSize: Theme.h6 * root.s
                    elide: Text.ElideRight
                }
            }
        }

        // stat line: battery gauge, codec, profile flip.
        Row {
            width: parent.width
            spacing: 10 * root.s
            visible: root.battery >= 0 || (root.connected && root.isCurrentSink)

            Row {
                visible: root.battery >= 0
                spacing: 6 * root.s
                // a boxy battery pictogram: hairline body, a fill that eases
                // as the level moves (red when low), and a terminal nub.
                Item {
                    anchors.verticalCenter: parent.verticalCenter
                    implicitWidth: 17 * root.s
                    implicitHeight: 9 * root.s

                    Rectangle {
                        width: parent.width - 2 * root.s
                        height: parent.height
                        radius: 1.5 * root.s
                        color: "transparent"
                        border.width: Theme.borderWidth
                        border.color: Theme.cardInkDim
                        Rectangle {
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.leftMargin: 1.5 * root.s
                            width: Math.max(0, (parent.width - 3 * root.s) * Math.max(0, Math.min(1, root.battery / 100)))
                            height: parent.height - 3 * root.s
                            radius: 1 * root.s
                            color: root.lowBattery ? Theme.error : Theme.cardInk
                            Behavior on width { NumberAnimation { duration: Motion.standard; easing.type: Motion.easeStandard } }
                        }
                    }
                    Rectangle {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        width: 1.5 * root.s
                        height: parent.height * 0.42
                        radius: 1 * root.s
                        color: Theme.cardInkDim
                    }
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.battery + "%"
                    color: root.lowBattery ? Theme.error : Theme.cardInk
                    font.family: Theme.fontPrimary
                    font.pixelSize: Theme.h6 * root.s
                    font.features: ({ "tnum": 1 })
                }
            }

            PopoutChip {
                visible: root.connected && root.isCurrentSink && Audio.btCodec.length > 0
                anchors.verticalCenter: parent.verticalCenter
                s: root.s
                label: Audio.btCodec
            }
            PopoutChip {
                visible: root.connected && root.isCurrentSink && Audio.profileLabel().length > 0
                anchors.verticalCenter: parent.verticalCenter
                s: root.s
                glyph: "swap_horiz"
                label: Audio.profileLabel()
                act: true
                onClicked: Audio.toggleProfile()
            }
        }

        // volume, bound to the bluez sink.
        Item {
            id: vol
            width: parent.width
            height: 22 * root.s
            visible: root.connected && root.isCurrentSink && Audio.sink && Audio.sink.audio
            readonly property real frac: (Audio.sink && Audio.sink.audio) ? Math.max(0, Math.min(1, Audio.sink.audio.volume)) : 0
            MaterialIcon {
                id: volIcon
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                size: 15 * root.s
                name: "speaker"
                color: Theme.cardInkDim
            }
            Text {
                id: volPct
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                text: Math.round(vol.frac * 100) + "%"
                color: Theme.cardInkDim
                font.family: Theme.fontPrimary
                font.pixelSize: Theme.h6 * root.s
                font.features: ({ "tnum": 1 })
            }
            Rectangle {
                id: volTrack
                anchors.left: volIcon.right
                anchors.right: volPct.left
                anchors.leftMargin: 12 * root.s
                anchors.rightMargin: 12 * root.s
                anchors.verticalCenter: parent.verticalCenter
                height: 3 * root.s
                radius: 1 * root.s
                color: Theme.cardLine
                Rectangle {
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width * vol.frac
                    height: parent.height
                    radius: 1 * root.s
                    color: Theme.cardInk
                }
                MouseArea {
                    anchors.fill: parent
                    anchors.margins: -7 * root.s
                    cursorShape: Qt.PointingHandCursor
                    function setAt(mx) {
                        if (!Audio.sink || !Audio.sink.audio)
                            return;
                        Audio.sink.audio.volume = Math.max(0, Math.min(1, (mx - 7 * root.s) / volTrack.width));
                    }
                    onPressed: mouse => setAt(mouse.x)
                    onPositionChanged: mouse => { if (pressed) setAt(mouse.x); }
                }
            }
        }

        // primary action.
        PopoutAction {
            width: parent.width
            s: root.s
            enabled: !root.connecting && !root.disconnecting
            label: root.disconnecting ? "Disconnecting…"
                : root.pairing ? "Pairing…"
                : root.connecting ? "Connecting…"
                : root.connected ? "Disconnect"
                : root.paired ? "Connect"
                : "Pair"
            onClicked: root.primaryActed()
        }

        // make this connected audio device the default output.
        PopoutAction {
            width: parent.width
            visible: root.connected && root.audioCapable && !root.isCurrentSink && root.sinkNodeFor(root.device) !== null
            s: root.s
            destructive: true
            label: "Set as output"
            onClicked: Audio.setOutput(root.sinkNodeFor(root.device))
        }

        // detail: opens under the "!", carrying the rest.
        Item {
            width: parent.width
            clip: true
            height: root.detailOpen ? detailCol.implicitHeight : 0
            Behavior on height { NumberAnimation { duration: Motion.rowReveal; easing.type: Motion.rowRevealCurve } }
            opacity: root.detailOpen ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Motion.rowFade } }

            Column {
                id: detailCol
                width: parent.width
                spacing: 0
                topPadding: 3 * root.s

                Rectangle { width: parent.width; height: Theme.borderWidth; color: Theme.cardLine }
                Item { width: 1; height: 4 * root.s }

                PopoutDetailRow { width: parent.width; s: root.s; label: "Type"; value: BtLink.typeLabel(root.device) }
                PopoutDetailRow { width: parent.width; s: root.s; label: "Address"; value: root.present ? root.device.address : "" }
                PopoutDetailRow { width: parent.width; s: root.s; label: "State"; value: root.present ? BluetoothDeviceState.toString(root.device.state) : "" }
                PopoutDetailRow {
                    width: parent.width
                    visible: root.connected
                    s: root.s
                    label: "Connected"
                    value: BtLink.durationText(BtLink.durationFor(root.present ? root.device.address : ""))
                }
                PopoutDetailRow {
                    width: parent.width
                    s: root.s
                    label: "Trusted"
                    toggle: true
                    on: root.present && root.device.trusted
                    onToggled: if (root.present) root.device.trusted = !root.device.trusted
                }
                PopoutDetailRow {
                    width: parent.width
                    s: root.s
                    label: "Wake host"
                    toggle: true
                    on: root.present && root.device.wakeAllowed
                    onToggled: if (root.present) root.device.wakeAllowed = !root.device.wakeAllowed
                }
                PopoutDetailRow {
                    width: parent.width
                    visible: root.present && root.device.blocked
                    s: root.s
                    label: "Blocked"
                    toggle: true
                    on: root.present && root.device.blocked
                    onToggled: if (root.present) root.device.blocked = !root.device.blocked
                }

                Item { width: 1; height: 4 * root.s; visible: root.capChips.length > 0 }
                Flow {
                    width: parent.width
                    spacing: 4 * root.s
                    visible: root.capChips.length > 0
                    Repeater {
                        model: root.capChips
                        delegate: PopoutChip {
                            required property var modelData
                            s: root.s
                            glyph: modelData.g
                            label: modelData.l
                        }
                    }
                }

                Item { width: 1; height: 6 * root.s }
                PopoutAction {
                    width: parent.width
                    visible: root.paired
                    s: root.s
                    destructive: true
                    label: "Forget this device"
                    onClicked: root.forgetActed()
                }
            }
        }
    }
}
