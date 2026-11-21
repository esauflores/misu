pragma ComponentBehavior: Bound

import QtQuick
import qs.services

// A card made of other plugins' cards (`parts`: their Popout.qml as
// Components). With `tabs` (one { glyph, label } per part) it shows one part
// at a time under a row of tab chips and keeps the last one picked; without,
// it stacks them as sections of one card: an inset hairline between and the
// parts' facing padding traded for the cards' own inner gap, leaving out any
// part `shown` sets false. Each part gets the card's scale, `open`
// (while it shows), its close request and its share of maxHeight; a part
// asking for the keyboard asks for the card.
PopoutBody {
    id: root

    property list<Component> parts
    property var tabs: []
    property int current: 0
    property var shown: []

    readonly property bool tabbed: root.tabs.length > 0
    readonly property real pad: 11 * root.s
    // At a seam: the padding each stacked part has on its facing edge (the
    // cards' standard pad), and the gap kept on either side of the hairline.
    readonly property real seamCut: 11 * root.s
    readonly property real seamGap: 9 * root.s
    readonly property real tabsH: root.tabbed ? tabRow.implicitHeight + root.pad * 2 : 0

    function partShown(i) {
        return root.tabbed ? i === root.current : root.shown[i] !== false;
    }

    implicitWidth: parts.implicitWidth
    implicitHeight: root.tabsH + parts.implicitHeight

    wantsKeyboard: {
        for (let i = 0; i < rep.count; i++) {
            const d = rep.itemAt(i) as PartSlot;
            if (d && d.visible && d.body && d.body.wantsKeyboard) return true;
        }
        return false;
    }

    PopoutCard { anchors.fill: parent }

    Row {
        id: tabRow
        visible: root.tabbed
        x: root.pad
        y: root.pad
        spacing: 5 * root.s
        Repeater {
            model: root.tabs
            delegate: PopoutChip {
                required property var modelData
                required property int index
                s: root.s
                glyph: modelData.glyph
                label: modelData.label
                act: true
                on: index === root.current
                onClicked: root.current = index
            }
        }
    }

    component PartSlot: Item {
        id: slot
        required property int index
        readonly property PopoutBody body: loader.item as PopoutBody
        // a later stacked section, with a seam above it
        readonly property bool groupSection: slot.index > 0 && !root.tabbed
        readonly property real sep: slot.groupSection ? Theme.borderWidth : 0
        // the hairline's and the part's tops; at a seam both ride up into
        // the paddings either side, leaving seamGap around the line
        readonly property real lineY: slot.groupSection ? root.seamGap - root.seamCut : 0
        readonly property real partY: slot.groupSection ? slot.lineY + slot.sep + root.seamGap - root.seamCut : 0

        visible: root.partShown(slot.index)
        implicitWidth: slot.body ? slot.body.implicitWidth : 0
        implicitHeight: slot.visible ? slot.partY + loader.height : 0

        // What this part may take: the card's cap less the tabs, or less the
        // parts stacked with it.
        function share() {
            if (root.maxHeight <= 0) return 0;
            if (root.tabbed) return root.maxHeight - root.tabsH;
            let others = 0;
            for (let i = 0; i < rep.count; i++) {
                const d = rep.itemAt(i) as PartSlot;
                if (d && i !== slot.index) others += d.implicitHeight;
            }
            return root.maxHeight - others - slot.partY;
        }

        Loader {
            id: loader
            y: slot.partY
            width: root.width
            // a tab is built the first time it is picked, then kept
            active: !root.tabbed || slot.visible || loader.item !== null
            sourceComponent: root.parts[slot.index]
            onLoaded: {
                const part = loader.item as PopoutBody;
                part.s = Qt.binding(() => root.s);
                part.open = Qt.binding(() => root.open && slot.visible);
                part.maxHeight = Qt.binding(() => slot.share());
                part.requestClose.connect(root.requestClose);
            }
        }
        // inset like the cards' own dividers; over the part, whose skin
        // overlaps the seam
        Rectangle {
            visible: slot.sep > 0
            x: root.pad
            y: slot.lineY
            width: root.width - root.pad * 2
            height: slot.sep
            color: Theme.cardLine
        }
    }

    Column {
        id: parts
        y: root.tabsH
        Repeater {
            id: rep
            model: root.parts.length
            delegate: PartSlot {}
        }
    }
}
