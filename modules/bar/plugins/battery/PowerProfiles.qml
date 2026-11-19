pragma Singleton
pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io

// power-profiles-daemon through powerprofilesctl, read at startup and after
// each change.
Singleton {
    id: root

    property bool available: false
    property string profile: ""
    property var profiles: []

    function poll() { if (!query.running) query.running = true; }
    function setProfile(name) {
        root.profile = name;
        Quickshell.execDetached(["powerprofilesctl", "set", name]);
        pollLater.restart();
    }

    Process {
        id: query
        command: ["powerprofilesctl", "list"]
        stdout: StdioCollector {
            onStreamFinished: {
                const list = [];
                let cur = "";
                for (const line of text.split("\n")) {
                    const m = line.match(/^(\*?)\s*([a-z-]+):\s*$/);
                    if (!m) continue;
                    list.push(m[2]);
                    if (m[1] === "*") cur = m[2];
                }
                // order: saver, balanced, performance
                const order = ["power-saver", "balanced", "performance"];
                list.sort((a, b) => order.indexOf(a) - order.indexOf(b));
                root.profiles = list;
                root.profile = cur;
                root.available = list.length > 0;
            }
        }
        onExited: code => { if (code !== 0) root.available = false; }
    }
    Timer { id: pollLater; interval: 400; onTriggered: root.poll() }
    Component.onCompleted: root.poll()
}
