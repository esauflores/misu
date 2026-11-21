import QtQuick
import "../../popouts"
import "../settings" as PluginSettings
import "../session" as PluginSession

// The brand mark's card: the settings (capture modes) over the session
// actions (lock, suspend, log out, restart, power off).
PopoutGroup {
    parts: [
        Component { PluginSettings.Popout {} },
        Component { PluginSession.Popout {} }
    ]
}
