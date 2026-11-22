pragma Singleton
pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Services.Notifications

// Misu is the session's notification daemon. Every notification is kept
// (tracked) until dismissed: `history` is the list newest first, `popups` the
// ones still inside their on-screen timeout (none while `dnd` is on).
Singleton {
    id: root

    property var arrivals: ({})        // notification id -> arrival ms
    // Do not disturb: new notifications go to history without a popup.
    property bool dnd: false
    property real newestArrivalMs: 0
    property real seenMs: 0
    property var popups: []
    // notification id -> ms when its popup leaves (absent: it stays, critical)
    property var deadlines: ({})
    // ids of popups under the pointer, which don't expire
    property var held: ({})

    readonly property var history: {
        const vals = server.trackedNotifications ? server.trackedNotifications.values : [];
        return vals.slice().reverse();
    }
    readonly property bool hasUnread: root.history.length > 0 && root.newestArrivalMs > root.seenMs

    function markSeen() { root.seenMs = Date.now(); }
    function dismiss(n) {
        if (!n) return;
        root.dropPopup(n);
        n.dismiss();
    }
    function clearAll() {
        const all = root.history.slice();
        for (const n of all) n.dismiss();
        root.popups = [];
    }
    function dropPopup(n) { root.popups = root.popups.filter(p => p !== n); }

    // The pointer over a popup holds it; leaving gives it a fresh 3 s at least.
    function hold(n, on) {
        if (!n) return;
        const h = Object.assign({}, root.held);
        if (on) h[n.id] = true;
        else {
            delete h[n.id];
            if (root.deadlines[n.id] !== undefined && root.popups.indexOf(n) >= 0)
                root.deadlines[n.id] = Math.max(root.deadlines[n.id], Date.now() + 3000);
        }
        root.held = h;
    }

    // Each popup leaves at its own deadline, set when it arrived, so the
    // stack changing (and its cards being rebuilt) doesn't restart anyone's.
    Timer {
        interval: 250
        repeat: true
        running: root.popups.length > 0
        onTriggered: {
            const now = Date.now();
            const keep = root.popups.filter(p => {
                const d = root.deadlines[p.id];
                return d === undefined || root.held[p.id] || d > now;
            });
            if (keep.length !== root.popups.length) root.popups = keep;
        }
    }

    // `now` is the caller's clock, so a binding re-reads the label as it ticks.
    function timeLabel(n, now) {
        const t = n ? root.arrivals[n.id] : 0;
        if (!t) return "";
        const s = Math.floor(((now ?? Date.now()) - t) / 1000);
        if (s < 60) return "now";
        if (s < 3600) return Math.floor(s / 60) + "m";
        if (s < 86400) return Math.floor(s / 3600) + "h";
        const d = new Date(t);
        return (d.getMonth() + 1) + "/" + d.getDate();
    }

    // Popup lifetime in ms: the sender's timeout, 5 s by default, never for
    // critical ones (they stay until clicked).
    function popupTimeout(n) {
        if (n.urgency === NotificationUrgency.Critical) return 0;
        return n.expireTimeout > 0 ? n.expireTimeout : 5000;
    }

    NotificationServer {
        id: server
        keepOnReload: true
        bodySupported: true
        bodyMarkupSupported: true
        bodyHyperlinksSupported: true
        actionsSupported: true
        imageSupported: true
        persistenceSupported: true

        onNotification: n => {
            n.tracked = true;
            const id = n.id;
            n.closed.connect(() => {
                root.dropPopup(n);
                delete root.deadlines[id];
            });
            // carried over a bar reload: already seen, history only (no
            // popup, no "now", no unread dot)
            if (n.lastGeneration) return;
            const now = Date.now();
            const a = Object.assign({}, root.arrivals);
            a[id] = now;
            root.arrivals = a;
            root.newestArrivalMs = now;
            const t = root.popupTimeout(n);
            if (t > 0) root.deadlines[id] = now + t;
            else delete root.deadlines[id];
            if (!root.dnd)
                root.popups = [n].concat(root.popups.filter(p => p.id !== id)).slice(0, 5);
        }
    }
}
