pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import qs.services
import "../../popouts"
import qs.plugins.calendar

// Calendar card, flat like the others: the CALENDAR title, today in large
// type (the date, its weekday and month, the time at the right), a hairline,
// then the month grid. The clock ticks only while open.
PopoutBody {
    id: root

    readonly property real pad: 11 * root.s
    readonly property real indent: 7 * root.s
    readonly property var loc: Qt.locale()

    implicitWidth: 272 * root.s
    implicitHeight: content.implicitHeight + root.pad * 2

    SystemClock {
        id: clock
        precision: SystemClock.Minutes
        enabled: root.open
    }

    PopoutCard { anchors.fill: parent }

    Column {
        id: content
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: root.pad
        spacing: 8 * root.s

        PopoutTitle {
            text: "CALENDAR"
            s: root.s
        }

        // today
        Item {
            width: parent.width
            height: day.implicitHeight

            Text {
                id: day
                anchors.left: parent.left
                anchors.leftMargin: root.indent
                text: clock.date.getDate()
                color: Theme.cardInk
                font.family: Theme.fontPrimary
                font.pixelSize: Theme.h1 * root.s
                font.weight: Font.Medium
                font.features: ({ "tnum": 1 })
            }
            Column {
                anchors.left: day.right
                anchors.leftMargin: 10 * root.s
                anchors.verticalCenter: day.verticalCenter
                spacing: 1 * root.s
                Text {
                    text: root.loc.standaloneDayName(clock.date.getDay(), Locale.LongFormat)
                    color: Theme.cardInk
                    font.family: Theme.fontPrimary
                    font.pixelSize: Theme.h4 * root.s
                    font.weight: Font.DemiBold
                }
                Text {
                    text: root.loc.standaloneMonthName(clock.date.getMonth(), Locale.LongFormat) + " " + clock.date.getFullYear()
                    color: Theme.cardInkDim
                    font.family: Theme.fontPrimary
                    font.pixelSize: Theme.h6 * root.s
                }
            }
            Text {
                anchors.right: parent.right
                anchors.rightMargin: root.indent
                anchors.verticalCenter: day.verticalCenter
                text: TimeFormat.format(clock.date)
                color: Theme.cardInkDim
                font.family: Theme.fontPrimary
                font.pixelSize: Theme.h3 * root.s
                font.features: ({ "tnum": 1 })
            }
        }

        Rectangle {
            width: parent.width
            height: 1
            color: Theme.cardLine
        }

        CalendarGrid {
            width: parent.width
            s: root.s
            open: root.open
        }
    }
}
