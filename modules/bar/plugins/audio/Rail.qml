pragma ComponentBehavior: Bound

import QtQuick
import "../../rail"
import qs.plugins.audio

// Audio rail buttons: the speaker (audio-output) opens the audio card, the mic
// (audio-input) toggles mute; both take a hover wheel for volume. Icons follow
// the reference buckets: muted wins, then >66 high, >33 medium, >0 low.
RailItem {
    id: root

    widgetId: "audio-output"

    readonly property bool output: root.widgetId === "audio-output"
    readonly property var node: root.output ? Audio.sink : Audio.source
    readonly property int pct: root.node && root.node.audio ? Math.round(root.node.audio.volume * 100) : 0
    readonly property bool muted: root.node && root.node.audio ? root.node.audio.muted : false

    function glyph() {
        if (!root.output)
            return root.muted || root.pct === 0 ? "mic_off" : "mic";
        if (root.muted || root.pct === 0)
            return "volume_off";
        return root.pct > 50 ? "volume_up" : root.pct > 15 ? "volume_down" : "volume_mute";
    }

    // Step +-0.05 clamped to [0,1], on the default sink or source.
    function scrollBy(steps) {
        if (root.node && root.node.audio) {
            const v = root.node.audio.volume + (steps > 0 ? 0.05 : -0.05);
            root.node.audio.volume = Math.max(0, Math.min(1, v));
        }
    }

    icon: root.glyph()
    scrollable: true
    onScrolled: steps => root.scrollBy(steps)
    onClicked: {
        if (root.output)
            root.openCard("audio");
        else if (root.node && root.node.audio)
            root.node.audio.muted = !root.node.audio.muted;
    }
}
