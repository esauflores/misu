import QtQuick

// The root of every plugin rail widget (plugins/<name>/Rail.qml), what
// RailWidget talks to: it sets `edge`, `s` (the rail's scale) and `widgetId`,
// and forwards `menuRequested` (open card `id` beside `ownerRect`).
Item {
    property string edge: "right"
    property real s: 1
    property string widgetId: ""
    signal menuRequested(string id, rect ownerRect)
}
