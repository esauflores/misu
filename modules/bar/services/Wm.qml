pragma Singleton
pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: root
    readonly property bool isWm: (Quickshell.env("WM_SOCK") || "") !== ""

    function focusWorkspace(name) {
        const n = Number(name);
        if (Number.isInteger(n) && n >= 0 && n <= 9)
            root.wmMsg(["workspace", String(n)]);
    }
    function cycleWorkspace(dir) {
        const current = root.wmMe?.number ?? 1;
        // Workspace 0 has its own shortcut and dot.
        const next = current === 0 ? 1 : current + (dir > 0 ? 1 : -1);
        if (next >= 1) root.focusWorkspace(next);
    }
    // wm: what `wm msg subscribe` says, by id. Each event carries the whole
    // seat or screen; "gone" only its id.
    property var wmSeats: ({})
    property var wmScreens: ({})
    property var wmWindows: ({})

    function wmMsg(args) {
        Quickshell.execDetached(["wm", "msg", "seat", "0"].concat(args));
    }

    function wmEvent(line) {
        let e;
        try { e = JSON.parse(line); } catch (err) { return; }
        const key = e.event === "seat" ? "wmSeats" : e.event === "screen" ? "wmScreens"
            : e.event === "window" ? "wmWindows" : "";
        if (key === "") return;
        const next = Object.assign({}, root[key]);
        if (e.change === "gone") delete next[e.id];
        else next[e.id] = e;
        root[key] = next;
    }

    // The seat the host's devices drive: the user's.
    readonly property var wmMe: root.wmSeats[0] || null
    readonly property string focusedOutput: {
        const screen = root.wmMe ? root.wmScreens[root.wmMe.screen] : null;
        return screen ? screen.name : "";
    }
    // The connected screens' numbered workspaces and the dedicated AI workspace.
    readonly property var workspaces: {
        const busy = {};
        for (const w of Object.values(root.wmWindows)) busy[w.workspace] = true;
        const screens = Object.values(root.wmScreens);
        screens.sort((a, b) => a.position - b.position);
        const me = root.wmMe;
        const entry = (screen, id, number) => ({
            name: String(number), number, occupied: busy[id] === true,
            active: screen.connected && screen.active === id, focused: me !== null && me.workspace === id
        });
        const out = [];
        for (const screen of screens) {
            if (screen.connected)
                screen.workspaces.forEach((id, i) => out.push(entry(screen, id, i + 1)));
            if (screen.ai_workspace != null)
                out.push(entry(screen, screen.ai_workspace, 0));
        }
        return out;
    }
    // The rail's dots: 1 to the highest workspace that holds windows or is
    // shown, at least five, with no gaps (on 7, 6 shows too), then the
    // dedicated AI workspace. Joined, so a binding on it only changes when
    // the names do.
    readonly property string dotsKey: {
        let count = 5;
        for (const w of root.workspaces)
            if (w.number > count && (w.occupied || w.active || w.focused))
                count = w.number;
        const names = Array.from({ length: count }, (_, i) => i + 1);
        if (root.workspaces.some(w => w.number === 0))
            names.push(0);
        return names.join(" ");
    }

    Process {
        id: wmSubscribe
        command: ["wm", "msg", "subscribe"]
        running: root.isWm
        onStarted: {
            root.wmSeats = {};
            root.wmScreens = {};
            root.wmWindows = {};
        }
        // wm restarted, or the socket hiccuped: listen again.
        onExited: if (root.isWm) wmRetry.restart()
        stdout: SplitParser {
            onRead: line => root.wmEvent(line)
        }
    }
    Timer {
        id: wmRetry
        interval: 1000
        onTriggered: wmSubscribe.running = true
    }
}
