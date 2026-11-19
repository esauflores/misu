pragma Singleton
pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io

// Screen recording state for the record card and rail mark, from
// `misu-record status` (read when the bar starts, when misu-record wakes it
// over IPC after a start or stop, and every few seconds while recording, in
// case a wake was missed), and its saved settings (`misu-record area|audio`).
Singleton {
    id: root

    property bool recording: false
    property real started: 0          // epoch seconds
    property string file: ""
    property string area: "screen"    // screen or region
    property string audio: "none"     // none, mic or computer
    // seconds recorded, ticking while recording
    property int elapsed: 0

    function refresh() { status.running = true; }
    function start() { Quickshell.execDetached(["misu-record", "start"]); }
    function stop() { Quickshell.execDetached(["misu-record", "stop"]); }
    function setArea(a) {
        root.area = a;
        Quickshell.execDetached(["misu-record", "area", a]);
    }
    function setAudio(a) {
        root.audio = a;
        Quickshell.execDetached(["misu-record", "audio", a]);
    }

    Process {
        id: status
        running: true
        command: ["misu-record", "status"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const st = JSON.parse(this.text);
                    root.recording = st.recording === true;
                    root.started = st.started || 0;
                    root.file = st.file || "";
                    root.tick();
                } catch (e) {
                    root.recording = false;
                }
            }
        }
    }
    Process {
        running: true
        command: ["misu-record", "area"]
        stdout: StdioCollector { onStreamFinished: if (this.text.trim()) root.area = this.text.trim() }
    }
    Process {
        running: true
        command: ["misu-record", "audio"]
        stdout: StdioCollector { onStreamFinished: if (this.text.trim()) root.audio = this.text.trim() }
    }

    function tick() {
        root.elapsed = root.recording ? Math.max(0, Math.floor(Date.now() / 1000 - root.started)) : 0;
    }
    Timer {
        interval: 1000
        running: root.recording
        repeat: true
        onTriggered: {
            root.tick();
            if (root.elapsed % 5 === 0) root.refresh();
        }
    }

    IpcHandler {
        target: "record"
        function wake(): void { root.refresh(); }
    }
}
