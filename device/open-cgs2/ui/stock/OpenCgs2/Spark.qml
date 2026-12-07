import QtQuick 2.14
import QtQuick.Shapes 1.14

// A line through `values`, oldest first, over a fill fading down, scaled to their range: GPU
// geometry built off the GUI thread and smoothed by a multisampled layer, drawn again only when
// the values change.
Shape {
    id: spark
    property var values: []
    property color tint: "#00d55b"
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
            out.push(Qt.point(pad + i * (width - 2 * pad) / (v.length - 1),
                              pad + (1 - (v[i] - lo) / (hi - lo)) * (height - 2 * pad)));
        return out;
    }
    readonly property var area: points.length < 2 ? [] : points.concat([Qt.point(points[points.length - 1].x, height), Qt.point(points[0].x, height)])

    asynchronous: true
    layer.enabled: true
    layer.samples: 4

    ShapePath {
        strokeColor: "transparent"
        fillGradient: LinearGradient {
            x1: 0; y1: 0; x2: 0; y2: spark.height
            GradientStop { position: 0; color: Qt.rgba(spark.tint.r, spark.tint.g, spark.tint.b, 0.35) }
            GradientStop { position: 1; color: Qt.rgba(spark.tint.r, spark.tint.g, spark.tint.b, 0) }
        }
        PathPolyline { path: spark.area }
    }
    ShapePath {
        strokeColor: spark.tint
        strokeWidth: spark.lineWidth
        fillColor: "transparent"
        capStyle: ShapePath.RoundCap
        joinStyle: ShapePath.RoundJoin
        PathPolyline { path: spark.points }
    }
}
