pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import qs.services

ListView {
    id: list

    required property PopoutBody card
    property int selection: 0
    property bool keepSelection: false

    width: parent.width
    clip: true
    currentIndex: selection
    boundsBehavior: Flickable.StopAtBounds
    highlightFollowsCurrentItem: false
    Behavior on height { NumberAnimation { duration: Motion.dur(120); easing.type: Easing.OutCubic } }

    // Clipboard refreshes keep the selected position if it still exists.
    onModelChanged: selection = keepSelection ? Math.min(selection, Math.max(0, model.length - 1)) : 0

    function moveSelection(by: int): void {
        const n = list.model.length;
        if (n === 0) return;
        list.selection = (list.selection + by % n + n) % n;
        list.positionViewAtIndex(list.selection, ListView.Contain);
    }

    function reset(): void {
        list.selection = 0;
        list.positionViewAtBeginning();
    }

    ScrollBar.vertical: PopoutScrollBar {
        parent: list.card
        s: list.card.s
        view: list
    }
}
