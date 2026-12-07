import QtQuick 2.14
import QtQuick.Shapes 1.14

// A circular gauge: `value` between `from` and `to` as an arc, in `tint`. Geometry drawn by the
// GPU, smoothed by a multisampled layer that is drawn again only when the arc changes.
Shape {
    id: ring
    property real value: 0
    property real from: 0
    property real to: 1
    property color tint: Theme.accent
    property real thickness: 22
    readonly property real progress: Math.max(0, Math.min(1, (value - from) / (to - from)))
    readonly property real r: Math.min(width, height) / 2 - thickness / 2

    implicitWidth: 360
    implicitHeight: 360
    asynchronous: true
    layer.enabled: true
    layer.samples: 4

    ShapePath {
        fillColor: "transparent"
        strokeColor: Theme.surfaceHigh
        strokeWidth: ring.thickness
        capStyle: ShapePath.RoundCap
        PathAngleArc {
            centerX: ring.width / 2
            centerY: ring.height / 2
            radiusX: ring.r
            radiusY: ring.r
            startAngle: 135
            sweepAngle: 270
        }
    }
    ShapePath {
        fillColor: "transparent"
        strokeColor: ring.progress > 0 ? ring.tint : "transparent"
        strokeWidth: ring.thickness
        capStyle: ShapePath.RoundCap
        PathAngleArc {
            centerX: ring.width / 2
            centerY: ring.height / 2
            radiusX: ring.r
            radiusY: ring.r
            startAngle: 135
            sweepAngle: Math.max(0.1, 270 * ring.progress)
        }
    }
}
