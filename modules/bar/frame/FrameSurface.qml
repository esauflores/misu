pragma ComponentBehavior: Bound
// `transitions:` below replaces Popout's instead of appending after them
// (the first match wins); default-property children still append.
pragma ListPropertyAssignBehavior: ReplaceIfNotDefault

import QtQuick
import QtQuick.Controls
import qs.services
import "../popouts"
import "../plugins/index.js" as Plugins
// Every plugin's card, built from `bodies` below; importing the folders also
// gets each plugin's files indexed by Quickshell's config scanner.
import "../plugins/audio" as PluginAudio
import "../plugins/battery" as PluginBattery
import "../plugins/bluetooth" as PluginBluetooth
import "../plugins/calendar" as PluginCalendar
import "../plugins/aiusage" as PluginAiUsage
import "../plugins/mpris" as PluginMpris
import "../plugins/network" as PluginNetwork
import "../plugins/notifications" as PluginNotifications
import "../plugins/launcher" as PluginLauncher
import "../plugins/clipboard" as PluginClipboard
import "../plugins/wallpaper" as PluginWallpaper
import "../plugins/keys" as PluginKeys
import "../plugins/record" as PluginRecord
import "../plugins/agent" as PluginAgent
import "../plugins/session" as PluginSession
import "../plugins/settings" as PluginSettings
import "../plugins/share" as PluginShare
import "../plugins/quicksettings" as PluginQuickSettings
import "../plugins/ai" as PluginAi
import "../plugins/traymenu" as PluginTrayMenu
import "../plugins/updates" as PluginUpdates

// One rail card: plugins/<kind>/Popout.qml riding the shared Popout, sliding
// out of the right rail. The card is built on first open and kept, so
// reopening only runs the reveal; its `open` drops on close, which stops its
// scans and timers.
Popout {
    id: root

    property var record: null
    property string anchor: "right"
    property bool menuOpen: false
    // The trigger center along the rail (the button, or the rail's middle).
    property real triggerAlong: -1

    signal requestClose()

    readonly property real minWidth: record && record.minWidth ? record.minWidth : 200
    readonly property string kind: record ? record.kind : ""
    // stays true through the close slide so the body tears down only once flush.
    readonly property bool effectiveOpen: menuOpen || prog > 0.004
    // the body asks for the keyboard (a text field open in it).
    readonly property bool wantsKeyboard: !!(root.card && root.card.wantsKeyboard)

    edge: anchor
    align: "center"
    hoverOpen: false
    pinned: root.menuOpen
    alongCenter: root.triggerAlong

    openW: Math.max(root.minWidth * root.s, root.card ? root.card.implicitWidth : 0)
    // Capped to a share of the screen; anything taller scrolls inside the card.
    readonly property real contentH: root.card ? root.card.implicitHeight : 0
    readonly property bool overflows: root.contentH > root.maxH
    readonly property real maxH: Math.round(root.height * Config.cardMaxHeight)
    openH: Math.min(root.contentH, root.maxH)
    // Cards float off the frame lip.
    edgeGap: 10 * root.s
    // The border is drawn on the card's visible (revealing, resizing) edge by
    // Popout, not on the content, which is laid at the final size.
    outlined: true

    // The card for each plugin with one (plugins/index.js), by kind.
    readonly property var bodies: ({
        aiusage: aiusageBody, audio: audioBody, battery: batteryBody, bluetooth: bluetoothBody,
        calendar: calendarBody, clipboard: clipboardBody, keys: keysBody, launcher: launcherBody,
        mpris: mprisBody, network: networkBody, notifications: notificationsBody, record: recordBody, agent: agentBody,
        session: sessionBody, settings: settingsBody, share: shareBody, wallpaper: wallpaperBody,
        quicksettings: quicksettingsBody, ai: aiBody, traymenu: traymenuBody
    })
    readonly property Component pluginBody: Plugins.hasPopout(root.kind) ? root.bodies[root.kind] ?? null : null
    // the loaded card
    readonly property PopoutBody card: body.item as PopoutBody

    Component { id: aiusageBody; PluginAiUsage.Popout {} }
    Component { id: audioBody; PluginAudio.Popout {} }
    Component { id: batteryBody; PluginBattery.Popout {} }
    Component { id: bluetoothBody; PluginBluetooth.Popout {} }
    Component { id: calendarBody; PluginCalendar.Popout {} }
    Component { id: clipboardBody; PluginClipboard.Popout {} }
    Component { id: keysBody; PluginKeys.Popout {} }
    Component { id: launcherBody; PluginLauncher.Popout {} }
    Component { id: mprisBody; PluginMpris.Popout {} }
    Component { id: networkBody; PluginNetwork.Popout {} }
    Component { id: notificationsBody; PluginNotifications.Popout {} }
    Component { id: recordBody; PluginRecord.Popout {} }
    Component { id: agentBody; PluginAgent.Popout {} }
    Component { id: sessionBody; PluginSession.Popout {} }
    Component { id: settingsBody; PluginSettings.Popout {} }
    Component { id: shareBody; PluginShare.Popout {} }
    Component { id: wallpaperBody; PluginWallpaper.Popout {} }
    Component { id: quicksettingsBody; PluginQuickSettings.Popout {} }
    Component { id: traymenuBody; PluginTrayMenu.Popout {} }
    Component { id: aiBody; PluginAi.Popout {} }

    property bool everOpened: false
    onMenuOpenChanged: if (root.menuOpen) { root.everOpened = true; scroller.contentY = 0; }

    // One quick 150 ms slide, zeroed by reduce-motion.
    transitions: [
        Transition {
            to: "open"
            NumberAnimation { property: "prog"; duration: Motion.dur(150); easing.type: Motion.menuSlideCurve }
        },
        Transition {
            from: "open"
            NumberAnimation { property: "prog"; duration: Motion.dur(150); easing.type: Motion.menuSlideCurve }
        }
    ]

    // The card's own skin scrolls with its content; a plain clip (no texture, so
    // text stays sharp) cuts it only when it overflows, and Popout's border
    // (outlined) redraws the edges the clip cuts off.
    //
    // The content (the card's skin with it) is placed where the card ends up:
    // a card resizing in place (a list expanding) is moved by its animated
    // height, so laid from its live top a card pinned to the screen's bottom
    // would first grow down past the edge, then slide back up.
    Item {
        width: root.openW
        height: root.openH
        y: root.vertical && !root.overflows
            ? root.alignPos(root.height, root.contentH) - root.alignPos(root.height, root.openH) : 0
        clip: root.overflows

        Flickable {
            id: scroller
            anchors.fill: parent
            contentWidth: width
            contentHeight: root.contentH
            interactive: root.overflows
            flickableDirection: Flickable.VerticalFlick
            // Wheel and touchpad only, so a drag on a fader never scrolls the card.
            acceptedButtons: Qt.NoButton
            boundsBehavior: Flickable.StopAtBounds

            Loader {
                id: body
                active: root.pluginBody !== null && (root.effectiveOpen || root.everOpened)
                width: root.openW
                height: root.contentH
                sourceComponent: root.pluginBody
                onLoaded: {
                    const card = body.item as PopoutBody;
                    card.s = Qt.binding(() => root.s);
                    card.open = Qt.binding(() => root.effectiveOpen);
                    card.requestClose.connect(root.requestClose);
                    // a card with a list sizes it to fit (keys), so its own
                    // header and footer stay in view instead of scrolling
                    card.maxHeight = Qt.binding(() => root.maxH);
                }
            }

            ScrollBar.vertical: PopoutScrollBar {
                s: root.s
                policy: root.overflows ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
            }
        }
    }

}
