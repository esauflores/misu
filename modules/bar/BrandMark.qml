pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import qs.services

// The brand seal: a black hole, an event horizon with a tilted accretion
// ring crossing in front of it.
// markText (a glyph or text) or markImage (an image path, shown in its own
// colors) replaces it. Pass the pixel size as `size` and the color as
// `color`.
Item {
    id: mark

    property real size: 13
    property color color: Theme.primary
    property int weight: Font.Medium
    // The drawn marks' line width in pixels; 0 sizes it from `size`.
    property real lineWidth: 0

    readonly property bool image: Theme.markSource.length > 0
    readonly property bool text: !mark.image && Theme.mark.length > 0
    readonly property string imageSource: !mark.image ? ""
        : (/^(file|qrc|image|https?):/.test(Theme.markSource) ? Theme.markSource
                                                              : "file://" + Theme.markSource)

    implicitWidth:  mark.text ? glyph.implicitWidth : mark.size
    implicitHeight: mark.text ? glyph.implicitHeight : mark.size

    Text {
        id: glyph
        visible: mark.text
        anchors.centerIn: parent
        text: Theme.mark
        color: mark.color
        font.family: Theme.fontJp
        font.weight: mark.weight
        font.pixelSize: mark.size
    }

    Image {
        anchors.centerIn: parent
        width: mark.size
        height: mark.size
        visible: mark.image
        source: mark.imageSource
        sourceSize.width: Math.round(mark.size * 2)
        sourceSize.height: Math.round(mark.size * 2)
        fillMode: Image.PreserveAspectFit
        smooth: true
    }

    readonly property bool drawn: !mark.image && !mark.text

    // The black hole: the ring's far side hidden behind the hole.
    Shape {
        id: hole
        visible: mark.drawn
        // Whole pixels throughout (box, stroke, radius), so the edges land on
        // the pixel grid instead of blurring across two pixels.
        width: Math.round(mark.size)
        height: width
        x: Math.round((mark.width - width) / 2)
        y: Math.round((mark.height - height) / 2)
        preferredRendererType: Shape.CurveRenderer

        readonly property real stroke: mark.lineWidth > 0 ? mark.lineWidth : Math.max(1, Math.round(hole.width * 0.09))
        readonly property real horizon: Math.round(hole.width * 0.27)   // event horizon radius
        readonly property real ringA: hole.width * 0.47       // accretion ring half-axes
        readonly property real ringB: hole.width * 0.1        // flat, so it crosses near the middle
        readonly property real tilt: -20 * Math.PI / 180

        // The ring as polylines: every point of its near half, and the points of
        // its far half that the hole doesn't cover.
        readonly property var ring: {
            const c = hole.width / 2, cos = Math.cos(hole.tilt), sin = Math.sin(hole.tilt);
            const hidden = hole.horizon + hole.stroke;
            const runs = [];
            let run = [];
            for (let i = 0; i <= 96; i++) {
                const t = i / 96 * 2 * Math.PI;
                const x = hole.ringA * Math.cos(t), y = hole.ringB * Math.sin(t);
                if (Math.sin(t) < 0 && Math.hypot(x, y) < hidden) {
                    if (run.length > 1) runs.push(run);
                    run = [];
                    continue;
                }
                run.push(Qt.point(c + x * cos - y * sin, c + x * sin + y * cos));
            }
            if (run.length > 1) runs.push(run);
            return runs;
        }

        ShapePath {
            strokeColor: mark.color
            strokeWidth: hole.stroke
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            PathAngleArc {
                centerX: hole.width / 2
                centerY: hole.height / 2
                radiusX: hole.horizon
                radiusY: hole.horizon
                startAngle: 0
                sweepAngle: 360
            }
        }
        ShapePath {
            strokeColor: mark.color
            strokeWidth: hole.stroke
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathMultiline { paths: hole.ring }
        }
    }
}
