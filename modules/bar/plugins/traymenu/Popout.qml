pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import "../../popouts"
import qs.services

// A tray item's menu (its DBusMenu) as a card out of the rail, like the
// others: the item's name, then its entries as rows. A submenu opens in
// place, under a back row; picking an entry runs it and closes the card.
// The tray (rail/Tray.qml) sets ShellState.trayMenu and trayTitle first.
PopoutBody {
    id: root

    readonly property real pad: 12 * root.s
    readonly property real rowH: 32 * root.s

    // The menus opened so far, the shown one last.
    property var stack: []
    readonly property var shown: stack.length > 0 ? stack[stack.length - 1] : ShellState.trayMenu
    onOpenChanged: if (root.open) root.stack = []
    Connections {
        target: ShellState
        function onTrayMenuChanged() { root.stack = []; }
    }

    QsMenuOpener { id: opener; menu: root.shown }

    implicitWidth: Math.max(220 * root.s, Math.min(360 * root.s, content.widest + 2 * root.pad))
    implicitHeight: content.implicitHeight + 2 * root.pad

    PopoutCard { anchors.fill: parent }

    Column {
        id: content
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: root.pad
        spacing: 8 * root.s

        // The widest row wants, for the card's width.
        property real widest: 0
        function measure() {
            let w = 0;
            for (let i = 0; i < rows.count; ++i) {
                const r = rows.itemAt(i);
                if (r) w = Math.max(w, r.implicitWidth);
            }
            content.widest = w;
        }

        PopoutHead {
            title: (root.stack.length > 0 && root.shown ? root.shown.text : ShellState.trayTitle).toUpperCase()
            s: root.s
        }

        Column {
            width: parent.width

            MenuRow {
                visible: root.stack.length > 0
                height: visible ? root.rowH : 0
                label: "Back"
                glyph: "‹"
                dim: true
                onTapped: root.stack = root.stack.slice(0, -1)
            }

            Repeater {
                id: rows
                model: opener.children
                onItemAdded: Qt.callLater(content.measure)
                onItemRemoved: Qt.callLater(content.measure)
                delegate: MenuRow {
                    id: row
                    required property var modelData
                    entry: modelData
                    label: modelData.isSeparator ? "" : modelData.text
                    height: modelData.isSeparator ? 9 * root.s : root.rowH
                    onImplicitWidthChanged: Qt.callLater(content.measure)
                    onTapped: {
                        const e = row.modelData;
                        if (e.isSeparator || !e.enabled) return;
                        if (e.hasChildren) {
                            root.stack = root.stack.concat([e]);
                        } else {
                            e.triggered();
                            root.requestClose();
                        }
                    }
                }
            }
        }
    }

    // One entry: a hairline for a separator, else a row with the check mark
    // or icon, the text and a submenu arrow.
    component MenuRow: PopoutRow {
        id: r
        property var entry: null
        property string label: ""
        property string glyph: ""
        property bool dim: false
        readonly property bool separator: !!entry && entry.isSeparator
        readonly property bool usable: !separator && (!entry || entry.enabled)
        readonly property bool checkable: !!entry && entry.buttonType !== QsMenuButtonType.None
        readonly property bool checked: !!entry && entry.checkState === Qt.Checked
        readonly property bool hasIcon: !!entry && !checkable && !!entry.icon

        s: root.s
        width: parent ? parent.width : 0
        enabled: usable
        opacity: separator || usable ? 1 : 0.45
        implicitWidth: lead.width + text.implicitWidth + (arrow.visible ? 24 * root.s : 0) + 28 * root.s

        Rectangle {
            visible: r.separator
            anchors.verticalCenter: parent.verticalCenter
            anchors.left: parent.left
            anchors.right: parent.right
            height: 1
            color: Theme.cardLine
        }

        Item {
            id: lead
            visible: !r.separator
            anchors.left: parent.left
            anchors.leftMargin: 12 * root.s
            anchors.verticalCenter: parent.verticalCenter
            width: r.checkable || r.hasIcon || r.glyph ? Theme.iconSm * root.s + 10 * root.s : 0
            height: Theme.iconSm * root.s

            Image {
                visible: r.hasIcon
                anchors.verticalCenter: parent.verticalCenter
                width: Theme.iconSm * root.s
                height: width
                sourceSize.width: width
                sourceSize.height: height
                source: r.hasIcon ? r.entry.icon : ""
                asynchronous: true
            }
            Rectangle {
                visible: r.checkable
                anchors.verticalCenter: parent.verticalCenter
                x: 2 * root.s
                width: 12 * root.s
                height: width
                radius: r.entry && r.entry.buttonType === QsMenuButtonType.RadioButton ? width / 2 : 2 * root.s
                color: r.checked ? Theme.cardInk : "transparent"
                border.width: 1
                border.color: r.checked ? Theme.cardInk : Theme.cardInkDim
            }
            Text {
                visible: r.glyph !== ""
                anchors.verticalCenter: parent.verticalCenter
                text: r.glyph
                color: Theme.cardInkDim
                font.family: Theme.fontPrimary
                font.pixelSize: Theme.h3 * root.s
            }
        }

        Text {
            id: text
            visible: !r.separator
            anchors.left: lead.right
            anchors.right: arrow.visible ? arrow.left : parent.right
            anchors.rightMargin: 12 * root.s
            anchors.verticalCenter: parent.verticalCenter
            text: r.label
            elide: Text.ElideRight
            color: r.dim ? Theme.cardInkDim : Theme.cardInk
            font.family: Theme.fontPrimary
            font.pixelSize: Theme.h5 * root.s
        }

        Text {
            id: arrow
            visible: !r.separator && !!r.entry && r.entry.hasChildren
            anchors.right: parent.right
            anchors.rightMargin: 12 * root.s
            anchors.verticalCenter: parent.verticalCenter
            text: "›"
            color: Theme.cardInkDim
            font.family: Theme.fontPrimary
            font.pixelSize: Theme.h3 * root.s
        }
    }
}
