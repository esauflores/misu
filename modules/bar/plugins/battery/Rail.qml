pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Shapes
import qs.services
import "../../rail"
import qs.plugins.battery

// Battery rail button: a battery filled to the charge, to the percent, when
// present; an unknown-battery mark when no battery is connected.
RailSlot {
    id: root

    widgetId: "battery"

    readonly property bool charging: Battery.present && (Battery.charging || Battery.full)

    implicitWidth: btn.implicitWidth
    implicitHeight: btn.implicitHeight

    RailButton {
        id: btn
        anchors.centerIn: parent
        edge: root.edge
        s: root.s
        icon: Battery.present ? "" : "battery_unknown"
        iconColor: Battery.present ? (Battery.low ? Theme.error : btn.foreground) : Theme.surfaceVariantText
        onClicked: root.menuRequested("battery", Qt.rect(btn.x, btn.y, btn.width, btn.height))

        // The battery in the glyph's height, on whole pixels: an outline
        // under a cap, and inside it, a pixel clear of the outline, a fill
        // rising to the charge. The inside is ~9 px tall, so the fill's top
        // row is shaded by what's left over: every percent shows. Charging,
        // a bolt the body's height stands beside it, and the pair is
        // centered as one, in a box at least the glyph's width (the hidden
        // glyph still counts in the button's measure).
        Item {
            id: cell
            visible: Battery.present
            width: Math.max(btn.glyphPx, pair.width)
            height: btn.glyphPx

            readonly property real u: btn.glyphPx / 16
            readonly property int line: Math.max(1, Math.round(cell.u))
            readonly property int gap: Math.max(1, Math.round(cell.u))
            readonly property int bodyW: Math.round(8 * cell.u)
            readonly property int bodyH: Math.round(13 * cell.u)
            readonly property int capW: Math.round(4 * cell.u)
            readonly property int capH: Math.max(1, Math.round(1.5 * cell.u))
            readonly property int inset: cell.line + cell.gap
            readonly property int insideH: cell.bodyH - 2 * cell.inset
            readonly property real fillH: cell.insideH * Battery.pct / 100
            readonly property int fullRows: Math.floor(cell.fillH)
            readonly property int boltGap: Math.max(2, Math.round(2 * cell.u))
            readonly property int boltH: cell.bodyH - 2 * cell.line
            readonly property int boltW: Math.round(cell.boltH * 0.6)

            Item {
                id: pair
                x: Math.round((cell.width - pair.width) / 2)
                width: cell.bodyW + (root.charging ? cell.boltGap + cell.boltW : 0)
                height: cell.height

                Rectangle {   // the cap
                    x: Math.round((cell.bodyW - width) / 2)
                    y: body.y - height
                    width: cell.capW
                    height: cell.capH
                    radius: height / 2
                    color: btn.iconColor
                }
                Rectangle {   // the outline
                    id: body
                    y: Math.round((cell.height - cell.capH - cell.bodyH) / 2) + cell.capH
                    width: cell.bodyW
                    height: cell.bodyH
                    radius: 1.5 * cell.u
                    color: "transparent"
                    border.width: cell.line
                    border.color: btn.iconColor

                    Rectangle {   // whole rows of the fill
                        x: cell.inset
                        y: body.height - cell.inset - height
                        width: body.width - 2 * cell.inset
                        height: cell.fullRows
                        color: btn.iconColor
                    }
                    Rectangle {   // the part row above, shaded by its share
                        visible: cell.fillH > cell.fullRows
                        x: cell.inset
                        y: body.height - cell.inset - cell.fullRows - 1
                        width: body.width - 2 * cell.inset
                        height: 1
                        color: btn.iconColor
                        opacity: cell.fillH - cell.fullRows
                    }
                }
                Shape {   // the bolt (Material's bolt glyphs blur at this size)
                    visible: root.charging
                    x: cell.bodyW + cell.boltGap
                    y: body.y + cell.line
                    width: cell.boltW
                    height: cell.boltH
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        strokeWidth: 0
                        strokeColor: "transparent"
                        fillColor: btn.iconColor
                        scale: Qt.size(cell.boltW / 6, cell.boltH / 10)
                        PathSvg { path: "M 3.7 0 L 0 5.8 L 2.7 5.8 L 1.9 10 L 6 4 L 3.3 4 Z" }
                    }
                }
            }
        }
    }
}
