import QtQuick
import "../../popouts"
import "../agent" as PluginAgent
import "../aiusage" as PluginAiUsage
import qs.plugins.agent

// The AI card: the Claude and Codex usage over the agent seat's card (with
// its switch); usage alone when wm has no second seat.
PopoutGroup {
    shown: [true, Agent.present]
    parts: [
        Component { PluginAiUsage.Popout {} },
        Component { PluginAgent.Popout {} }
    ]
}
