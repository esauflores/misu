pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import qs.services

// The brand seal: a black hole. config.json markStyle picks "blackhole" (the
// default), "saturn" (the planet alone, its ring cutting a gap across it),
// "bold" (a tall italic Z with Saturn resting on its diagonal) or "line" (a
// thin Z whose diagonal is Saturn's ring).
// markText (a glyph or text) or markImage (an image path, shown in its own
// colours) replaces it. Pass the pixel size as `size` and the colour as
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

    // "line": a thin Z whose diagonal is Saturn, its ring running corner to
    // corner between the bars, the planet in the middle.
    Shape {
        id: zed
        visible: mark.drawn && Theme.markStyle === "line"
        anchors.centerIn: parent
        width: mark.size
        height: mark.size
        preferredRendererType: Shape.CurveRenderer

        readonly property real stroke: Math.max(1, mark.size * 0.09)
        readonly property real x0: mark.size * 0.14         // the bars' ends
        readonly property real x1: mark.size * 0.86
        readonly property real y0: mark.size * 0.15
        readonly property real y1: mark.size * 0.85
        readonly property real planet: mark.size * 0.2       // Saturn's radius
        readonly property real ringB: mark.size * 0.17         // the ring's half-thickness
        // The ring lies along the Z's diagonal, its ends at the bars' ends.
        readonly property real tilt: Math.atan2(zed.y0 - zed.y1, zed.x1 - zed.x0)
        readonly property real ringA: Math.hypot(zed.x1 - zed.x0, zed.y1 - zed.y0) / 2

        ShapePath {
            strokeColor: mark.color
            strokeWidth: zed.stroke
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            startX: zed.x0; startY: zed.y0
            PathLine { x: zed.x1; y: zed.y0 }
            PathMove { x: zed.x0; y: zed.y1 }
            PathLine { x: zed.x1; y: zed.y1 }
        }
        // The ring as a closed polyline, turned to the diagonal.
        readonly property var ring: {
            const c = mark.size / 2, cos = Math.cos(zed.tilt), sin = Math.sin(zed.tilt);
            const points = [];
            for (let i = 0; i <= 72; i++) {
                const t = i / 72 * 2 * Math.PI;
                const x = zed.ringA * Math.cos(t), y = zed.ringB * Math.sin(t);
                points.push(Qt.point(c + x * cos - y * sin, c + x * sin + y * cos));
            }
            return points;
        }
        ShapePath {
            strokeColor: mark.color
            strokeWidth: zed.stroke
            fillColor: "transparent"
            joinStyle: ShapePath.RoundJoin
            PathPolyline { path: zed.ring }
        }
        ShapePath {
            strokeColor: "transparent"
            fillColor: mark.color
            PathAngleArc {
                centerX: mark.size / 2
                centerY: mark.size / 2
                radiusX: zed.planet
                radiusY: zed.planet
                startAngle: 0
                sweepAngle: 360
            }
        }
    }

    // "saturn": the planet alone, filling the box; "bold": a tall
    // italic Z with Saturn resting on its diagonal. The ring's far half goes
    // behind the planet; its near half shows as tapered crescents outside the
    // planet (and the Z), and as a gap (in `cutColor`, the surface behind the
    // mark) where it crosses in front of them. Drawn in a 640-unit box and
    // scaled.
    property color cutColor: Theme.surface

    Item {
        visible: mark.drawn && (Theme.markStyle === "saturn" || Theme.markStyle === "bold")
        anchors.centerIn: parent
        width: mark.size
        height: mark.size

        Shape {
            id: bold
            readonly property bool withZed: Theme.markStyle === "bold"
            width: 640
            height: 640
            preferredRendererType: Shape.CurveRenderer
            transform: Scale { xScale: mark.size / 640; yScale: mark.size / 640 }

            // The Z: slanted bar ends, a diagonal narrower than the planet.
            readonly property var zed: [[160, 56], [520, 56], [260, 526], [528, 526], [490, 584],
                                        [118, 584], [378, 114], [122, 114]]
            readonly property real cx: bold.withZed ? 321 : 320   // the planet: on the diagonal,
            readonly property real cy: bold.withZed ? 316 : 300   // or alone and large
            readonly property real r: bold.withZed ? 112 : 168
            // The ring: an outer and an inner ellipse, nearly as long, so its
            // tips taper to points; tilted and a little below the planet's centre.
            readonly property real ringX: bold.withZed ? 321 : 320
            readonly property real ringY: bold.withZed ? 336 : 326
            readonly property real tilt: -16 * Math.PI / 180
            readonly property var outer: bold.withZed ? [244, 68] : [300, 88]
            readonly property var inner: bold.withZed ? [238, 42] : [292, 54]

            function inZed(x, y) {
                if (!bold.withZed) return false;
                let inside = false;
                const p = bold.zed;
                for (let i = 0, j = p.length - 1; i < p.length; j = i++) {
                    if ((p[i][1] > y) !== (p[j][1] > y)
                        && x < (p[j][0] - p[i][0]) * (y - p[i][1]) / (p[j][1] - p[i][1]) + p[i][0])
                        inside = !inside;
                }
                return inside;
            }
            function onRing(ax, t) {
                const x = ax[0] * Math.cos(t), y = ax[1] * Math.sin(t);
                const c = Math.cos(bold.tilt), s = Math.sin(bold.tilt);
                return Qt.point(bold.ringX + x * c - y * s, bold.ringY + x * s + y * c);
            }
            // A stretch of the ring, t0..t1, as a closed outline.
            function band(t0, t1) {
                const n = Math.max(2, Math.ceil(Math.abs(t1 - t0) / 0.04));
                const out = [], back = [];
                for (let i = 0; i <= n; i++) {
                    const t = t0 + (t1 - t0) * i / n;
                    out.push(bold.onRing(bold.outer, t));
                    back.unshift(bold.onRing(bold.inner, t));
                }
                return out.concat(back, [out[0]]);
            }
            // The near half (t 0..π) split where its middle line enters or leaves
            // the Z or the planet: [{ over, path }], over = in front of them.
            readonly property var near: {
                const runs = [], steps = 160;
                let from = 0, over = null;
                for (let i = 0; i <= steps; i++) {
                    const t = Math.PI * i / steps;
                    const m = bold.onRing([(bold.outer[0] + bold.inner[0]) / 2, (bold.outer[1] + bold.inner[1]) / 2], t);
                    const here = bold.inZed(m.x, m.y) || Math.hypot(m.x - bold.cx, m.y - bold.cy) < bold.r;
                    if (over === null) over = here;
                    if (here !== over || i === steps) {
                        runs.push({ over: over, path: bold.band(from, t) });
                        from = t;
                        over = here;
                    }
                }
                return runs;
            }
            readonly property var planet: {
                const pts = [];
                for (let i = 0; i <= 96; i++) {
                    const a = i / 96 * 2 * Math.PI;
                    pts.push(Qt.point(bold.cx + bold.r * Math.cos(a), bold.cy + bold.r * Math.sin(a)));
                }
                return pts;
            }
            readonly property var zedPath: bold.withZed ? bold.zed.concat([bold.zed[0]]).map(p => Qt.point(p[0], p[1])) : []

            ShapePath {                                       // the ring's far half, behind
                strokeColor: "transparent"
                fillColor: mark.color
                PathPolyline { path: bold.band(Math.PI, 2 * Math.PI) }
            }
            ShapePath {                                       // the Z
                strokeColor: "transparent"
                fillColor: mark.color
                PathPolyline { path: bold.zedPath }
            }
            ShapePath {                                       // the planet
                strokeColor: "transparent"
                fillColor: mark.color
                PathPolyline { path: bold.planet }
            }
            ShapePath {                                       // the near half: gaps in front
                strokeColor: "transparent"
                fillColor: mark.cutColor
                PathMultiline { paths: bold.near.filter(r => r.over).map(r => r.path) }
            }
            ShapePath {                                       // and crescents outside
                strokeColor: "transparent"
                fillColor: mark.color
                PathMultiline { paths: bold.near.filter(r => !r.over).map(r => r.path) }
            }
        }
    }

    // "blackhole" (the default): an event horizon with a tilted accretion ring
    // crossing in front of it, its far side hidden behind the hole.
    Shape {
        id: hole
        visible: mark.drawn && Theme.markStyle !== "line" && Theme.markStyle !== "saturn"
            && Theme.markStyle !== "bold"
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
