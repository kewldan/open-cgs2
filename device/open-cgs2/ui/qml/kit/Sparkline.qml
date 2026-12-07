import QtQuick 2.14

// A line through `values`, oldest first, over a soft fill, scaled to their range.
Canvas {
    id: spark
    property var values: []
    property color tint: Theme.accent
    property real lineWidth: 4

    implicitWidth: 300
    implicitHeight: 96
    antialiasing: true

    onValuesChanged: requestPaint()
    onTintChanged: requestPaint()
    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()

    onPaint: {
        var ctx = getContext("2d");
        ctx.reset();
        var v = values || [];
        if (v.length < 2)
            return;
        var lo = Math.min.apply(null, v), hi = Math.max.apply(null, v);
        if (hi === lo)
            hi = lo + 1;
        var pad = lineWidth;
        function x(i) { return pad + i * (width - 2 * pad) / (v.length - 1); }
        function y(n) { return pad + (1 - (n - lo) / (hi - lo)) * (height - 2 * pad); }
        ctx.beginPath();
        ctx.moveTo(x(0), y(v[0]));
        for (var i = 1; i < v.length; i++)
            ctx.lineTo(x(i), y(v[i]));
        ctx.lineWidth = lineWidth;
        ctx.lineJoin = "round";
        ctx.strokeStyle = tint;
        ctx.stroke();
        ctx.lineTo(x(v.length - 1), height);
        ctx.lineTo(x(0), height);
        ctx.closePath();
        var g = ctx.createLinearGradient(0, 0, 0, height);
        g.addColorStop(0, Qt.rgba(tint.r, tint.g, tint.b, 0.28));
        g.addColorStop(1, Qt.rgba(tint.r, tint.g, tint.b, 0));
        ctx.fillStyle = g;
        ctx.fill();
    }
}
