pragma Singleton
pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io

// Pending package updates: the repos' from `checkupdates` (pacman-contrib; it
// syncs a copy of the databases, so pacman's own stay as they are) and the
// AUR's from `paru -Qua`. Counted a minute after the bar starts, then every
// three hours, and again when the update terminal's paru ends (it wakes this
// over IPC). A failed check keeps the last count.
// AUR updates land only once their AUR entry is 7 days old (base/paru/paru.conf):
// paru upgrades a run's repositories first, then refuses the held-back AUR
// packages and exits 1, so this count falls only as they age in.
Singleton {
    id: root

    property int repo: 0
    property int aur: 0
    readonly property int count: root.repo + root.aur

    function refresh() {
        if (!check.running)
            check.running = true;
    }

    // A terminal that runs the whole update, then waits for Enter, so its
    // output stays readable.
    function update() {
        Quickshell.execDetached(["foot", "--app-id", "misu-update", "-e", "sh", "-c",
            "paru; echo; qs -c misu ipc call updates refresh >/dev/null 2>&1; printf 'Press Enter to close. '; read -r _"]);
    }

    // Two lines: the repo count, then the AUR count. checkupdates exits 2 when
    // nothing is pending and 1 when it fails; paru -Qua exits 1 when nothing is.
    Process {
        id: check
        command: ["sh", "-c", "r=$(checkupdates --nocolor); [ $? = 1 ] && exit 1; "
            + "a=$(paru -Qua 2>/dev/null); "
            + "printf '%s\\n' \"$r\" | grep -c . ; printf '%s\\n' \"$a\" | grep -c . ; exit 0"]
        stdout: StdioCollector {
            onStreamFinished: {
                const n = this.text.trim().split("\n").map(x => parseInt(x, 10));
                if (n.length !== 2 || n.some(isNaN))
                    return;
                root.repo = n[0];
                root.aur = n[1];
            }
        }
    }

    Timer {
        interval: 60 * 1000
        running: true
        onTriggered: root.refresh()
    }
    Timer {
        interval: 3 * 60 * 60 * 1000
        running: true
        repeat: true
        onTriggered: root.refresh()
    }

    IpcHandler {
        target: "updates"
        function refresh(): void { root.refresh(); }
    }
}
