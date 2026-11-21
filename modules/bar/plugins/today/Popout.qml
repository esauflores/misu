import QtQuick
import "../../popouts"
import "../calendar" as PluginCalendar
import "../notifications" as PluginNotifications

// The clock's card: the calendar over the notifications.
PopoutGroup {
    parts: [
        Component { PluginCalendar.Popout {} },
        Component { PluginNotifications.Popout {} }
    ]
}
