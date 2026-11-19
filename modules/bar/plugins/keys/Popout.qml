pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import Quickshell
import Quickshell.Io
import "../../popouts"
import "../../popouts/match.js" as Match
import "../.."
import qs.services

// Key bindings card (Super+K): the wm bindings (not the laptop's volume,
// media and brightness keys), in the config's order, as
// keycaps and what it does, from the config wm runs
// ($XDG_STATE_HOME/rice/wm-config.json, written by misu-wm-config). Type to
// filter by key or action, Up/Down to move, Enter or a click runs the
// binding on seat 0 (`wm msg seat 0 <action>`), Esc closes. Takes the
// keyboard while open (keyboard: "exclusive" in index.js).
Item {
    id: root

    property real s: 1
    property bool open: false
    signal requestClose()

    readonly property real pad: 12 * root.s
    readonly property real rowH: 34 * root.s
    readonly property real headH: 24 * root.s
    // The tallest the card may be (FrameSurface sets it from the screen); the
    // list gives up rows to fit, so the search field and the key hints stay.
    property real maxHeight: 0
    readonly property int rows: 10
    readonly property color ink: Theme.ink(Theme.effectiveSurface)
    readonly property color inkDim: Theme.inkOn(Theme.effectiveSurface, Theme.surfaceVariantText, 3.0)
    readonly property color line: Qt.rgba(root.ink.r, root.ink.g, root.ink.b, 0.14)

    property string query: ""
    property int current: 0

    // ── bindings ───────────────────────────────────────────────────────────────
    property var bindings: []
    FileView {
        id: configFile
        path: (Quickshell.env("XDG_STATE_HOME") || (Quickshell.env("HOME") + "/.local/state")) + "/rice/wm-config.json"
        watchChanges: true
        printErrors: false
        onFileChanged: reload()
        onLoaded: {
            try {
                const config = JSON.parse(configFile.text());
                const b = config.bindings || {};
                root.aiWorkspace = config.ai_workspace === true;
                // the laptop's own keys (volume, media, brightness) say what they do
                // on the key, so they're left out
                const keys = Object.keys(b).filter(k => b[k] && !k.startsWith("XF86"));
                // numbered keys doing the same to their number (Super+1..9:
                // workspace 1..9) share one row, "1~9", and arrow keys doing the
                // same in their direction (Super+Left/Right: focus left/right)
                // one row with each arrow; such a row only lists its keys
                const arrows = ["Left", "Up", "Down", "Right"];
                const rows = [], groups = {};
                for (const k of keys) {
                    const m = k.match(/^(.*\+)([1-9]|Left|Right|Up|Down)$/);
                    const digit = m && /^[1-9]$/.test(m[2]);
                    const word = m ? (digit ? m[2] : m[2].toLowerCase()) : "";
                    const shape = m ? b[k].replace(new RegExp("\\b" + word + "\\b"), "#") : "";
                    if (m && shape !== b[k]) {
                        const id = (digit ? "n|" : "a|") + m[1] + "|" + shape;
                        if (!groups[id]) {
                            groups[id] = { prefix: m[1], shape: shape, digit: digit, steps: [], keys: [] };
                            rows.push(groups[id]);
                        }
                        groups[id].steps.push(m[2]);
                        groups[id].keys.push(k);
                        continue;
                    }
                    rows.push({ keys: root.keycaps(k), action: b[k], label: root.describe(b[k]) });
                }
                const out = [];
                for (const r of rows) {
                    if (!r.shape) {
                        out.push(r);
                    } else if (r.steps.length < 2) {
                        for (const k of r.keys)
                            out.push({ keys: root.keycaps(k), action: b[k], label: root.describe(b[k]) });
                    } else if (r.digit) {
                        const span = r.steps[0] + "~" + r.steps[r.steps.length - 1];
                        out.push({ keys: root.keycaps(r.prefix + span), action: "",
                                   label: root.describe(r.shape).replace("#", span) });
                    } else {
                        const dirs = arrows.filter(d => r.steps.indexOf(d) >= 0);
                        out.push({ keys: root.keycaps(r.prefix.slice(0, -1)).concat(dirs.map(d => root.keyNames[d])),
                                   action: "",
                                   label: root.describe(r.shape).replace("#", dirs.map(d => d.toLowerCase()).join(" / ")) });
                    }
                }
                for (const r of out) r.group = root.groupOf(r.action || r.label);
                root.bindings = root.groups.reduce((all, g) => all.concat(out.filter(r => r.group === g)), []);

            } catch (e) {
                console.warn("misu keys: can't read " + configFile.path + ": " + e);
                root.bindings = [];
            }
        }
    }

    // "Mod+Shift+Left" -> ["Super", "Shift", "←"]
    readonly property var keyNames: ({
        "Mod": "Super", "Left": "←", "Right": "→", "Up": "↑", "Down": "↓",
        "Return": "↵", "space": "Space", "Escape": "Esc", "Print": "PrtSc"
    })
    function keycaps(combo) {
        return combo.split("+").map(k => root.keyNames[k] || (k.length === 1 ? k.toUpperCase() : k));
    }
    // The sections, in order, and which one a binding (its action, or a
    // grouped row's label) goes in.
    readonly property var groups: ["Windows", "Workspaces", "Apps", "Bar", "System"]
    function groupOf(action) {
        if (/^(close|fullscreen|focus|move) /.test(action + " ") && !/workspace/.test(action)) return "Windows";
        if (/workspace/.test(action)) return "Workspaces";
        if (/^spawn qs -c misu ipc call menu toggle /.test(action) || / card$/.test(action)) return "Bar";
        if (/^spawn (misu-|wm |misu-wm-config)/.test(action) || action === "restart") return "System";
        return "Apps";
    }
    // Whether Super+0's workspace 0 is the AI's (config ai_workspace).
    property bool aiWorkspace: false
    // The default browser's name, for the binding that opens it.
    property string browser: ""
    onBrowserChanged: configFile.reload()
    Process {
        running: true
        command: ["xdg-mime", "query", "default", "x-scheme-handler/https"]
        stdout: StdioCollector {
            onStreamFinished: {
                const e = DesktopEntries.byId(this.text.trim().replace(/\.desktop$/, ""));
                root.browser = e ? e.name : "";
            }
        }
    }
    // What a binding does, in words: wm's own actions as written (a few
    // reworded), bar cards by name, apps as "launch <app>" (a desktop
    // entry's name when it's started by one).
    readonly property var named: ({
        "close": "close window",
        "fullscreen": "fullscreen window",
        // "#" is a grouped row's directions
        "move #": "move window #",
        "move left": "move window left",
        "move right": "move window right",
        "move up": "move window up",
        "move down": "move window down",
        "restart": "restart wm",
        "spawn misu-wm-config >/dev/null && wm msg reload": "reload wm config",
        "spawn misu-lock": "lock the screen",
        "spawn misu-shot region": "screenshot a region",
        "spawn misu-shot output": "screenshot the screen",
        "spawn misu-bar-mode toggle": "bar in screenshots: show / hide",
        "spawn misu-record toggle": "record the screen",
        "spawn foot": "launch terminal",
        "spawn nautilus": "launch Nautilus"
    })
    function describe(action) {
        if (root.named[action]) return root.named[action];
        if (action === "workspace 0" && root.aiWorkspace) return "AI workspace";
        let m = action.match(/^move-to-workspace (\S+) follow$/);
        if (m) return "move window to workspace " + m[1];
        m = action.match(/^spawn qs -c misu ipc call menu toggle (\S+)/);
        if (m) return m[1] + " card";
        if (/^spawn gtk-launch .*x-scheme-handler\/https/.test(action))
            return "launch " + (root.browser || "browser");
        m = action.match(/^spawn gtk-launch (\S+)$/);
        if (m) {
            const e = DesktopEntries.byId(m[1]);
            return "launch " + (e ? e.name : m[1]);
        }
        m = action.match(/^spawn (?:foot -e )?(\S+)/);
        if (m) return "launch " + m[1];
        return action;
    }

    // ── matching ───────────────────────────────────────────────────────────────
    readonly property var matches: {
        const q = root.query.trim().toLowerCase();
        if (q === "") return root.bindings;
        return root.bindings.filter(b => b.label.toLowerCase().includes(q)
            || b.action.toLowerCase().includes(q)
            || b.keys.join("+").toLowerCase().includes(q));
    }
    onMatchesChanged: root.current = 0

    function run(b) {
        if (!b || !b.action) return;   // a 1~9 row only lists its keys
        root.requestClose();
        Quickshell.execDetached(["wm", "msg", "seat", "0", b.action]);
    }
    function move(by) {
        const n = root.matches.length;
        if (n === 0) return;
        root.current = (root.current + by + n) % n;
        list.positionViewAtIndex(root.current, ListView.Contain);
    }

    // Fresh search each time it opens, with the field focused.
    onOpenChanged: if (root.open) {
        search.reset();
        root.current = 0;
        list.positionViewAtBeginning();
    }

    implicitWidth: 420 * root.s
    implicitHeight: content.implicitHeight + root.pad * 2

    PopoutCard { anchors.fill: parent }

    Column {
        id: content
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: root.pad
        spacing: 10 * root.s

        PopoutHead {
            id: head
            s: root.s
            title: "KEYS"
            note: root.matches.length + (root.matches.length === 1 ? " binding" : " bindings")
        }
        PopoutSearch {
            id: search
            s: root.s
            placeholder: "Search keys or actions…"
            page: root.rows
            onTextChanged: root.query = search.text
            onAccepted: root.run(root.matches[root.current])
            onMove: by => root.move(by)
        }

        ListView {
            id: list
            width: parent.width
            // $rows rows and the group titles among them, so none is cut
            height: {
                const n = Math.max(1, Math.min(root.rows, root.matches.length));
                let heads = 0;
                for (let i = 0; i < Math.min(n, root.matches.length); i++)
                    if (i === 0 || root.matches[i - 1].group !== root.matches[i].group) heads++;
                const want = n * root.rowH + heads * root.headH;
                if (root.maxHeight <= 0) return want;
                // everything but the list: head, search, hairline, hints, gaps
                const chrome = root.pad * 2 + head.height + search.height + 1 + hints.height
                    + content.spacing * 4;
                return Math.max(root.rowH, Math.min(want, root.maxHeight - chrome));
            }
            clip: true
            model: root.matches
            currentIndex: root.current
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: scroll
            highlightFollowsCurrentItem: false
            Behavior on height { NumberAnimation { duration: Motion.dur(120); easing.type: Easing.OutCubic } }

            delegate: Item {
                id: slot
                required property var modelData
                required property int index
                // the first row of a group carries the group's name
                readonly property bool heads: slot.index === 0
                    || root.matches[slot.index - 1].group !== slot.modelData.group
                width: list.width
                height: (slot.heads ? root.headH : 0) + root.rowH

                Text {
                    visible: slot.heads
                    x: 12 * root.s
                    height: root.headH
                    verticalAlignment: Text.AlignBottom
                    bottomPadding: 4 * root.s
                    text: slot.modelData.group.toUpperCase()
                    color: root.inkDim
                    font.family: Theme.fontPrimary
                    font.pixelSize: Theme.h6 * root.s
                    font.letterSpacing: 1 * root.s
                }

                PopoutRow {
                    id: row
                    readonly property var modelData: slot.modelData
                    readonly property int index: slot.index

                    y: slot.heads ? root.headH : 0
                    width: list.width
                    height: root.rowH
                    s: root.s
                    selected: row.index === root.current
                    onTapped: root.run(row.modelData)

                    // the keys, as hairline keycaps
                    Row {
                        id: caps
                        anchors.left: parent.left
                        anchors.leftMargin: 12 * root.s
                        anchors.verticalCenter: parent.verticalCenter
                        width: 150 * root.s
                        spacing: 4 * root.s
                        Repeater {
                            model: row.modelData.keys
                            delegate: Rectangle {
                                id: cap
                                required property string modelData
                                width: Math.max(height, capText.implicitWidth + 10 * root.s)
                                height: 20 * root.s
                                radius: 3 * root.s
                                color: "transparent"
                                border.width: 1
                                border.color: root.line
                                Text {
                                    id: capText
                                    anchors.centerIn: parent
                                    text: cap.modelData
                                    color: row.selected ? root.ink : Theme.surfaceText
                                    font.family: Theme.fontPrimary
                                    font.pixelSize: Theme.h6 * root.s
                                }
                            }
                        }
                    }
                    // what it does
                    Text {
                        anchors.left: caps.right
                        anchors.right: enter.left
                        anchors.leftMargin: 8 * root.s
                        anchors.rightMargin: 8 * root.s
                        anchors.verticalCenter: parent.verticalCenter
                        text: Match.marked(row.modelData.label, root.query)
                        textFormat: Text.StyledText
                        color: row.selected ? root.ink : Theme.surfaceText
                        font.family: Theme.fontPrimary
                        font.pixelSize: Theme.h5 * root.s
                        font.weight: row.selected ? Font.Medium : Font.Normal
                        elide: Text.ElideRight
                    }
                    // Enter runs the selected row
                    MaterialIcon {
                        id: enter
                        anchors.right: parent.right
                        anchors.rightMargin: 10 * root.s
                        anchors.verticalCenter: parent.verticalCenter
                        name: "keyboard_return"
                        size: 14 * root.s
                        color: root.ink
                        opacity: row.selected && row.modelData.action ? 1 : 0
                    }
                }
            }

            Text {
                anchors.centerIn: parent
                visible: root.matches.length === 0
                text: root.bindings.length === 0 ? "No wm config yet"
                    : "No bindings match “" + root.query.trim() + "”"
                color: root.inkDim
                font.family: Theme.fontPrimary
                font.pixelSize: Theme.h5 * root.s
            }
        }

        // footer: the keys, on a hairline
        Rectangle { width: parent.width; height: 1; color: root.line }
        PopoutKeyHints {
            id: hints
            s: root.s
            keys: [["↵", "run"], ["↑↓", "move"], ["esc", "close"]]
        }
    }

    PopoutScrollBar { id: scroll; s: root.s; view: list }
}
