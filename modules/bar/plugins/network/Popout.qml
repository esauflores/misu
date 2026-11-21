pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import "../../popouts"
import "../.."
import qs.services
import qs.plugins.network

// Network popout: a frame-edge card (shared PopoutCard, so it opens and melts
// like the music card) leading with the current link (wired or the joined
// Wi-Fi, tap to disconnect), then a scrolling list with up to six rows in
// view and a fixed footer. Tap an open or saved
// network to join, or expand a secured one for its password. Wi-Fi power and scan
// ride the head. All live off the daemon `network` topic via the Network
// singleton; the surface takes the keyboard only while a password or hidden-
// network field is open (`wantsKeyboard`; any other click leaves the window's
// focus alone), and dismisses on an outside click.
PopoutBody {
    id: root

    // a hidden network has no scanned AP, so it joins through the daemon intent
    // with 802-11-wireless.hidden set; these drive the inline join card.
    property bool hiddenOpen: false
    property bool hiddenEnterprise: false
    property int hiddenPendingId: -1
    readonly property bool hiddenConnecting: hiddenPendingId !== -1
    property bool hiddenError: false
    readonly property bool hiddenReady: hiddenSsidField.value !== "" && !hiddenConnecting
        && (!hiddenEnterprise || (hiddenUsername.value.trim() !== "" && hiddenEntry.password !== ""))

    property Item expandedAp: null
    wantsKeyboard: root.open && (root.hiddenOpen || root.expandedAp !== null)

    function openHidden() {
        root.expandedAp = null;
        root.hiddenOpen = true;
        root.hiddenError = false;
        Qt.callLater(function() { if (hiddenSsidField.visible) hiddenSsidField.input.forceActiveFocus(); });
    }
    function cancelHidden() {
        root.hiddenOpen = false;
        root.hiddenPendingId = -1;
        root.hiddenEnterprise = false;
        hiddenSsidField.value = "";
        hiddenUsername.value = "";
        hiddenEntry.password = "";
        root.hiddenError = false;
        hiddenEntry.revealed = false;
    }
    function submitHidden() {
        if (!root.hiddenReady)
            return;
        root.hiddenError = false;
        root.hiddenPendingId = Network.connectWifi(hiddenSsidField.value, hiddenEntry.password, "", true, "",
            root.hiddenEnterprise ? hiddenUsername.value.trim() : "");
    }
    Connections {
        target: Network
        function onReplied(id, ok, error) {
            if (id !== root.hiddenPendingId)
                return;
            if (ok)
                root.cancelHidden();
            else {
                root.hiddenPendingId = -1;
                hiddenEntry.password = "";
                root.hiddenError = true;
            }
        }
    }

    readonly property real pad: 11 * root.s

    readonly property bool wifiOn: Network.wifiRadio
    readonly property bool wiredUp: Network.kind === "ethernet"
    readonly property bool wifiUp: Network.kind === "wifi"
    readonly property string activeSsid: Network.activeSsid
    property bool scanning: false

    // Keep the strongest AP per SSID and band. Count the connected band for
    // the band label even though its row is already shown above this list.
    readonly property var scanResults: {
        const aps = Network.accessPoints;
        const activeBand = aps.find(ap => ap?.active)?.band || "";
        const strongest = new Map();
        const firstBand = new Map();
        const multiBand = new Set();
        for (const ap of aps) {
            if (!ap?.ssid)
                continue;
            const band = ap.band || "";
            if (band) {
                if (!firstBand.has(ap.ssid))
                    firstBand.set(ap.ssid, band);
                else if (firstBand.get(ap.ssid) !== band)
                    multiBand.add(ap.ssid);
            }
            if (ap.ssid === root.activeSsid && (!activeBand || band === activeBand))
                continue;
            const key = ap.ssid + "\u0000" + band;
            const prev = strongest.get(key);
            if (!prev || (ap.strength || 0) > (prev.strength || 0))
                strongest.set(key, ap);
        }
        const available = Array.from(strongest.values());
        available.sort((a, b) => (b.strength || 0) - (a.strength || 0));
        return { available, multiBand };
    }
    readonly property var availableNets: scanResults.available
    onAvailableNetsChanged: if (root.availableNets.length > 0) root.scanning = false

    function secured(ap) { return ap && ap.security && ap.security !== "None"; }

    // signal as bars, the same steps as the rail icon.
    function bars(strength) {
        const s = strength || 0;
        return s > 75 ? "network_wifi" : s > 50 ? "network_wifi_3_bar"
            : s > 25 ? "network_wifi_2_bar" : s > 0 ? "network_wifi_1_bar" : "signal_wifi_0_bar";
    }

    readonly property int visibleRows: 6
    readonly property real networkRowHeight: 26 * root.s
    onHiddenOpenChanged: networkList.contentY = 0

    // misu: the list opens on the last scan's results and the rescan starts once
    // the card has finished revealing, so fresh results never re-sort the list
    // mid-slide.
    onOpenChanged: {
        if (root.open) {
            networkList.contentY = 0;
            Network.refreshState();
            openScan.restart();
        } else {
            openScan.stop();
            root.scanning = false;
            scanClear.stop();
            if (!root.hiddenConnecting)
                root.cancelHidden();
        }
    }
    Timer { id: openScan; interval: Motion.dur(150) + 50; onTriggered: root.scan() }

    Timer { id: rescan; interval: 30000; repeat: true; running: root.open && root.wifiOn; onTriggered: Network.refresh() }
    Timer { id: scanClear; interval: 15000; onTriggered: root.scanning = false }

    function toggleWifi() { Network.setWifiEnabled(!root.wifiOn); }
    function scan() {
        if (!root.wifiOn)
            return;
        root.scanning = true;
        Network.refresh();
        scanClear.restart();
    }

    implicitWidth: 250 * root.s
    implicitHeight: content.implicitHeight + root.pad * 2

    PopoutCard { anchors.fill: parent }

    component NetworkTextField: Rectangle {
        id: box

        property alias input: field
        property alias value: field.text
        property alias revealed: eye.show
        required property string placeholder
        property Item nextField: null
        property Item previousField: nextField
        property bool secret: false
        property bool handlesEscape: true
        signal accepted()
        signal canceled()

        width: parent.width
        height: 26 * root.s
        radius: 3 * root.s
        color: "transparent"
        border.width: Theme.borderWidth
        border.color: Theme.cardLine

        TextInput {
            id: field
            KeyNavigation.tab: box.nextField
            KeyNavigation.backtab: box.previousField
            anchors.left: parent.left
            anchors.right: box.secret ? eye.left : parent.right
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            anchors.leftMargin: 8 * root.s
            anchors.rightMargin: (box.secret ? 4 : 8) * root.s
            verticalAlignment: TextInput.AlignVCenter
            color: Theme.cardInk
            font.family: Theme.fontPrimary
            font.pixelSize: Theme.h5 * root.s
            clip: true
            echoMode: box.secret && !eye.show ? TextInput.Password : TextInput.Normal
            onAccepted: {
                if (box.secret)
                    box.accepted();
                else if (box.nextField)
                    box.nextField.forceActiveFocus();
            }
            Keys.onEscapePressed: event => {
                event.accepted = box.handlesEscape;
                if (event.accepted)
                    box.canceled();
            }
            onActiveFocusChanged: if (activeFocus) Qt.callLater(networkList.reveal, field)
            Text {
                anchors.fill: parent
                verticalAlignment: Text.AlignVCenter
                text: box.placeholder
                color: Theme.cardInkDim
                font: field.font
                visible: field.text.length === 0 && !field.activeFocus
            }
        }
        MaterialIcon {
            id: eye
            property bool show: false
            visible: box.secret
            anchors.right: parent.right
            anchors.rightMargin: 7 * root.s
            anchors.verticalCenter: parent.verticalCenter
            size: 13 * root.s
            name: eye.show ? "visibility_off" : "visibility"
            color: Theme.cardInkDim
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: eye.show = !eye.show }
        }
    }

    component PasswordEntry: Column {
        id: entry

        property alias password: field.value
        property alias input: field.input
        property alias revealed: field.revealed
        property string placeholder: "Password"
        property Item tabTarget: null
        property Item backtabTarget: tabTarget
        property bool failed: false
        signal accepted()
        signal canceled()

        width: parent.width
        spacing: 4 * root.s

        NetworkTextField {
            id: field
            placeholder: entry.placeholder
            secret: true
            nextField: entry.tabTarget
            previousField: entry.backtabTarget
            handlesEscape: entry.tabTarget !== null
            onAccepted: entry.accepted()
            onCanceled: entry.canceled()
        }
        Text {
            width: parent.width
            visible: entry.failed
            text: "Wrong password or connection failed"
            color: Theme.error
            wrapMode: Text.WordWrap
            font.family: Theme.fontPrimary
            font.pixelSize: Theme.h6 * root.s
        }
    }

    // an available-network row: signal + SSID (+ lock), tap to join or, when a
    // password is needed, expand an inline field.
    component ApRow: Column {
        id: apr
        required property var ap
        readonly property bool expanded: root.expandedAp === apr
        property bool errorShown: false
        property int pendingId: -1
        readonly property bool connecting: pendingId !== -1
        readonly property bool sec: root.secured(apr.ap)
        readonly property bool enterprise: (apr.ap.security || "").split(" ").includes("802.1X")
        readonly property bool needsPw: apr.sec && !apr.ap.saved
        readonly property bool ready: !connecting
            && (!enterprise || !needsPw || (apUsername.value.trim() !== "" && apPassword.password !== ""))

        width: parent ? parent.width : 0
        spacing: 4 * root.s

        onHeightChanged: if (apr.expanded) Qt.callLater(networkList.reveal, apr)
        Component.onDestruction: apr.collapse()

        function collapse(): void {
            if (root.expandedAp === apr)
                root.expandedAp = null;
        }
        // closing the card folds an idle password row, so reopening it does
        // not take the keyboard.
        Connections {
            target: root
            function onOpenChanged() {
                if (!root.open && !apr.connecting) {
                    apr.collapse();
                    apPassword.password = "";
                    apUsername.value = "";
                }
            }
        }

        function doConnect() {
            if (!apr.ready)
                return;
            apr.errorShown = false;
            const username = apr.enterprise && apr.needsPw ? apUsername.value.trim() : "";
            apr.pendingId = Network.connectWifi(apr.ap.ssid, apr.needsPw ? apPassword.password : "",
                apr.ap.bssid, false, apr.ap.profileUuid, username);
        }
        Connections {
            target: Network
            function onReplied(id, ok, error) {
                if (id !== apr.pendingId)
                    return;
                apr.pendingId = -1;
                apPassword.password = "";
                if (ok) {
                    apr.collapse();
                    apUsername.value = "";
                } else {
                    apr.errorShown = true;
                }
            }
        }

        Item {
            width: parent.width
            height: root.networkRowHeight
            Rectangle {
                anchors.fill: parent
                radius: 3 * root.s
                color: apTap.pressed ? Qt.rgba(Theme.cardInk.r, Theme.cardInk.g, Theme.cardInk.b, 0.16)
                    : (apHover.hovered ? Qt.rgba(Theme.cardInk.r, Theme.cardInk.g, Theme.cardInk.b, 0.08) : "transparent")
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }
            MaterialIcon {
                id: apIcon
                anchors.left: parent.left
                anchors.leftMargin: 7 * root.s
                anchors.verticalCenter: parent.verticalCenter
                size: 14 * root.s
                name: root.bars(apr.ap.strength)
                color: Theme.cardInkDim
            }
            Text {
                anchors.left: apIcon.right
                anchors.leftMargin: 7 * root.s
                anchors.right: apMeta.left
                anchors.rightMargin: 6 * root.s
                anchors.verticalCenter: parent.verticalCenter
                text: apr.ap.ssid
                color: Theme.cardInk
                font.family: Theme.fontPrimary
                font.pixelSize: Theme.h5 * root.s
                elide: Text.ElideRight
            }
            Row {
                id: apMeta
                anchors.right: parent.right
                anchors.rightMargin: 8 * root.s
                anchors.verticalCenter: parent.verticalCenter
                spacing: 5 * root.s
                Text {
                    visible: !!apr.ap.band && root.scanResults.multiBand.has(apr.ap.ssid)
                    anchors.verticalCenter: parent.verticalCenter
                    text: apr.ap.band || ""
                    color: Theme.cardInkDim
                    font.family: Theme.fontPrimary
                    font.pixelSize: Theme.h6 * root.s
                }
                MaterialIcon {
                    visible: apr.sec
                    anchors.verticalCenter: parent.verticalCenter
                    size: 11 * root.s
                    name: "lock"
                    color: Theme.cardInkDim
                }
                Text {
                    visible: apr.connecting
                    anchors.verticalCenter: parent.verticalCenter
                    text: "…"
                    color: Theme.cardInkDim
                    font.family: Theme.fontPrimary
                    font.pixelSize: Theme.h6 * root.s
                }
            }
            HoverHandler { id: apHover; cursorShape: Qt.PointingHandCursor }
            MouseArea {
                id: apTap
                anchors.fill: parent
                onClicked: {
                    if (apr.needsPw) {
                        root.expandedAp = apr.expanded ? null : apr;
                        if (apr.expanded)
                            (apr.enterprise ? apUsername.input : apPassword.input).forceActiveFocus();
                    } else {
                        root.expandedAp = null;
                        apr.doConnect();
                    }
                }
            }
        }

        // inline password (secured, unsaved).
        Column {
            width: parent.width
            spacing: 4 * root.s
            visible: apr.needsPw && apr.expanded

            NetworkTextField {
                id: apUsername
                placeholder: "Username"
                visible: apr.enterprise
                nextField: apPassword.input
                onValueChanged: apr.errorShown = false
                onCanceled: apr.collapse()
            }
            PasswordEntry {
                id: apPassword
                tabTarget: apr.enterprise ? apUsername.input : null
                failed: apr.errorShown
                onAccepted: apr.doConnect()
                onCanceled: apr.collapse()
            }
            PopoutAction {
                width: parent.width
                s: root.s
                enabled: apr.ready
                label: apr.connecting ? "Connecting…" : "Connect"
                onClicked: apr.doConnect()
            }
        }
    }

    Column {
        id: content
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: root.pad
        spacing: 8 * root.s

        Column {
            id: header
            width: parent.width
            spacing: content.spacing

            // head: label, wifi toggle, scan.
            Item {
                width: parent.width
                height: 20 * root.s
                PopoutTitle {
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    text: "NETWORK"
                    s: root.s
                }
                Row {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 5 * root.s
                    PopoutHeadButton {
                        visible: root.wifiOn
                        s: root.s
                        glyph: "restart_alt"
                        active: root.scanning
                        spin: root.scanning
                        onClicked: root.scan()
                    }
                    PopoutHeadButton {
                        s: root.s
                        glyph: "wifi"
                        active: root.wifiOn
                        onClicked: root.toggleWifi()
                    }
                }
            }

            // OFF plate (wifi off and no wired link).
            Column {
                width: parent.width
                spacing: 7 * root.s
                visible: !root.wifiOn && !root.wiredUp
                topPadding: 6 * root.s
                bottomPadding: 4 * root.s
                MaterialIcon {
                    anchors.horizontalCenter: parent.horizontalCenter
                    size: 27 * root.s
                    name: "wifi"
                    color: Theme.cardInkDim
                    opacity: 0.5
                }
                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    text: "Wi-Fi is off"
                    color: Theme.cardInk
                    font.family: Theme.fontPrimary
                    font.pixelSize: Theme.h5 * root.s
                    font.weight: Font.DemiBold
                }
                PopoutAction {
                    anchors.horizontalCenter: parent.horizontalCenter
                    s: root.s
                    label: "Turn on"
                    onClicked: root.toggleWifi()
                }
            }

            // the current link, styled like the rows below: wired, the joined
            // Wi-Fi (tap to disconnect), or a join in progress.
            Item {
                id: current
                readonly property bool connecting: !root.wiredUp && !root.wifiUp
                    && Network.wifiConnectivity === "Connecting"
                width: parent.width
                height: 26 * root.s
                visible: root.wiredUp || root.wifiUp || current.connecting
                Rectangle {
                    anchors.fill: parent
                    radius: 3 * root.s
                    color: curTap.pressed ? Qt.rgba(Theme.cardInk.r, Theme.cardInk.g, Theme.cardInk.b, 0.16)
                        : (curHover.hovered ? Qt.rgba(Theme.cardInk.r, Theme.cardInk.g, Theme.cardInk.b, 0.08) : "transparent")
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }
                MaterialIcon {
                    id: curIcon
                    anchors.left: parent.left
                    anchors.leftMargin: 7 * root.s
                    anchors.verticalCenter: parent.verticalCenter
                    size: 14 * root.s
                    name: root.wiredUp ? "lan" : root.bars(Network.wifi.strength)
                    color: Theme.primary
                }
                Text {
                    anchors.left: curIcon.right
                    anchors.leftMargin: 7 * root.s
                    anchors.right: curState.left
                    anchors.rightMargin: 6 * root.s
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.wiredUp ? "Wired" : root.wifiUp ? root.activeSsid : "Joining…"
                    color: Theme.cardInk
                    font.family: Theme.fontPrimary
                    font.pixelSize: Theme.h5 * root.s
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                }
                Text {
                    id: curState
                    anchors.right: parent.right
                    anchors.rightMargin: 8 * root.s
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.wifiUp && curHover.hovered ? "Disconnect"
                        : current.connecting ? ""
                        : Network.vpnActive ? "VPN · " + Network.vpnName
                        : "Connected"
                    color: root.wifiUp && curHover.hovered ? Theme.error : Theme.cardInkDim
                    font.family: Theme.fontPrimary
                    font.pixelSize: Theme.h6 * root.s
                }
                HoverHandler { id: curHover; cursorShape: root.wifiUp ? Qt.PointingHandCursor : Qt.ArrowCursor }
                MouseArea {
                    id: curTap
                    anchors.fill: parent
                    enabled: root.wifiUp
                    onClicked: Network.disconnectWifi()
                }
            }
            Rectangle {
                width: parent.width
                height: 1
                color: Theme.cardLine
                visible: current.visible && root.wifiOn
            }
        }

        Flickable {
            id: networkList
            width: parent.width
            visible: root.wifiOn && height > 0
            height: {
                const available = root.maxHeight - 2 * root.pad - header.implicitHeight
                    - footer.implicitHeight - 2 * content.spacing;
                const sixRows = root.visibleRows * (root.networkRowHeight + networkRows.spacing) - networkRows.spacing;
                const preferred = root.hiddenOpen ? contentHeight : Math.min(contentHeight, sixRows);
                return Math.max(0, Math.min(available, preferred));
            }
            contentWidth: width
            contentHeight: scrollBody.implicitHeight
            clip: true
            flickableDirection: Flickable.VerticalFlick
            boundsBehavior: Flickable.StopAtBounds
            acceptedButtons: Qt.NoButton

            function scrollTo(offset: real): void {
                networkList.contentY = Math.max(0, Math.min(offset, networkList.contentHeight - networkList.height));
            }

            WheelHandler {
                target: null
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                enabled: networkList.contentHeight > networkList.height
                onWheel: event => {
                    const row = root.networkRowHeight + networkRows.spacing;
                    // Wayland can report pixels even for a physical wheel notch.
                    const usePixels = event.pixelDelta.y && (event.phase !== Qt.NoScrollPhase || !event.angleDelta.y);
                    const delta = usePixels ? event.pixelDelta.y * 1.5
                        : event.angleDelta.y / 120 * 3.5 * row;
                    networkList.scrollTo(networkList.contentY - delta);
                }
            }

            // Opening a row or moving keyboard focus can put a field below the
            // fold. Scroll the focused control into view inside this pane.
            function reveal(item: Item): void {
                if (!item || !item.visible || !networkList.visible)
                    return;
                networkRows.forceLayout();
                hiddenForm.forceLayout();
                scrollBody.forceLayout();
                const top = item.mapToItem(scrollBody, 0, 0).y;
                const bottom = top + item.height;
                const current = networkList.contentY;
                const wanted = top < current ? top
                    : bottom > current + networkList.height ? Math.min(top, bottom - networkList.height)
                    : current;
                networkList.scrollTo(wanted);
            }

            ScrollBar.vertical: PopoutScrollBar {
                parent: root
                s: root.s
                view: networkList
            }
            Column {
                id: scrollBody
                width: networkList.width

                Column {
                    id: networkRows
                    width: parent.width
                    spacing: 2 * root.s
                    visible: !root.hiddenOpen
                    Repeater {
                        model: root.availableNets
                        delegate: ApRow {
                            required property var modelData
                            ap: modelData
                        }
                    }
                    Text {
                        width: parent.width
                        visible: root.availableNets.length === 0
                        horizontalAlignment: Text.AlignHCenter
                        text: root.scanning ? "Scanning…" : "No networks found"
                        color: Theme.cardInkDim
                        font.family: Theme.fontPrimary
                        font.pixelSize: Theme.h6 * root.s
                        topPadding: 2 * root.s
                    }
                }

                Column {
                    id: hiddenForm
                    width: parent.width
                    spacing: 4 * root.s
                    visible: root.hiddenOpen

                    NetworkTextField {
                        id: hiddenSsidField
                        placeholder: "Network name (SSID)"
                        nextField: root.hiddenEnterprise ? hiddenUsername.input : hiddenEntry.input
                        previousField: hiddenEntry.input
                        onValueChanged: root.hiddenError = false
                        onCanceled: root.cancelHidden()
                    }
                    PopoutAction {
                        width: parent.width
                        s: root.s
                        enabled: !root.hiddenConnecting
                        label: root.hiddenEnterprise ? "Use personal Wi-Fi" : "Use enterprise sign-in"
                        onClicked: {
                            root.hiddenEnterprise = !root.hiddenEnterprise;
                            root.hiddenError = false;
                            hiddenEntry.password = "";
                            hiddenEntry.revealed = false;
                        }
                    }
                    NetworkTextField {
                        id: hiddenUsername
                        placeholder: "Username"
                        visible: root.hiddenEnterprise
                        nextField: hiddenEntry.input
                        previousField: hiddenSsidField.input
                        onValueChanged: root.hiddenError = false
                        onCanceled: root.cancelHidden()
                    }
                    PasswordEntry {
                        id: hiddenEntry
                        placeholder: root.hiddenEnterprise ? "Password" : "Password (leave empty if open)"
                        tabTarget: hiddenSsidField.input
                        backtabTarget: root.hiddenEnterprise ? hiddenUsername.input : hiddenSsidField.input
                        failed: root.hiddenError
                        onPasswordChanged: root.hiddenError = false
                        onAccepted: root.submitHidden()
                        onCanceled: root.cancelHidden()
                    }
                    PopoutAction {
                        width: parent.width
                        s: root.s
                        enabled: root.hiddenReady
                        label: root.hiddenConnecting ? "Connecting…" : "Connect"
                        onClicked: root.submitHidden()
                    }
                    PopoutAction {
                        width: parent.width
                        s: root.s
                        label: "Cancel"
                        onClicked: root.cancelHidden()
                    }
                }
            }
        }

        Column {
            id: footer
            width: parent.width
            spacing: content.spacing
            visible: root.wifiOn

            Rectangle {
                width: parent.width
                height: 1
                color: Theme.cardLine
            }
            Text {
                width: parent.width
                rightPadding: 7 * root.s
                horizontalAlignment: Text.AlignRight
                text: "Hidden network…"
                color: hiddenLinkHover.hovered || root.hiddenOpen ? Theme.cardInk : Theme.cardInkDim
                font.family: Theme.fontPrimary
                font.pixelSize: Theme.h6 * root.s
                Behavior on color { ColorAnimation { duration: 120 } }
                HoverHandler { id: hiddenLinkHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.hiddenOpen ? root.cancelHidden() : root.openHidden() }
            }
        }
    }
}
