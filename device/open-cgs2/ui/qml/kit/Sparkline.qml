import QtQuick 2.14
import QtQuick.Shapes 1.14

// A line through `values`, oldest first, over a soft fill, scaled to their range. Geometry drawn
// by the GPU, smoothed by a multisampled layer that is drawn again only when the values change.
Shape {
    id: spark
    property var values: []
    property color tint: Theme.accent
    property real lineWidth: 4
    readonly property var points: {
        var v = values || [], out = [];
        if (v.length < 2)
            return out;
        var lo = Math.min.apply(null, v), hi = Math.max.apply(null, v);
        if (hi === lo)
            hi = lo + 1;
        var pad = lineWidth;
        for (var i = 0; i < v.length; i++)
            out.push(Qt.point(pad + i * (width - 2 * pad) / (v.length - 1), pad + (1 - (v[i] - lo) / (hi - lo)) * (height - 2 * pad)));
        return out;
    }
    readonly property var area: points.length < 2 ? [] : points.concat([Qt.point(points[points.length - 1].x, height), Qt.point(points[0].x, height)])

    implicitWidth: 300
    implicitHeight: 96
    asynchronous: true
    layer.enabled: true
    layer.samples: 4

    ShapePath {
        strokeColor: "transparent"
        fillGradient: LinearGradient {
            x1: 0
            y1: 0
            x2: 0
            y2: spark.height
            GradientStop { position: 0; color: Qt.rgba(spark.tint.r, spark.tint.g, spark.tint.b, 0.28) }
            GradientStop { position: 1; color: Qt.rgba(spark.tint.r, spark.tint.g, spark.tint.b, 0) }
        }
        PathPolyline { path: spark.area }
    }
    ShapePath {
        fillColor: "transparent"
        strokeColor: spark.points.length < 2 ? "transparent" : spark.tint
        strokeWidth: spark.lineWidth
        joinStyle: ShapePath.RoundJoin
        capStyle: ShapePath.RoundCap
        PathPolyline { path: spark.points }
    }
}
