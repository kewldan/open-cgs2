import QtQuick 2.14

// A circular gauge: `value` between `from` and `to` as an arc, in `tint`. Drawn again only when
// one of them changes.
Canvas {
    id: ring
    property real value: 0
    property real from: 0
    property real to: 1
    property color tint: Theme.accent
    property real thickness: 22

    implicitWidth: 360
    implicitHeight: 360
    antialiasing: true
    renderStrategy: Canvas.Immediate

    onValueChanged: requestPaint()
    onTintChanged: requestPaint()
    onWidthChanged: requestPaint()

    onPaint: {
        var ctx = getContext("2d");
        var r = Math.min(width, height) / 2 - thickness / 2;
        var start = Math.PI * 0.75, sweep = Math.PI * 1.5;
        var p = Math.max(0, Math.min(1, (value - from) / (to - from)));
        ctx.reset();
        ctx.lineWidth = thickness;
        ctx.lineCap = "round";
        ctx.strokeStyle = Theme.surfaceHigh;
        ctx.beginPath();
        ctx.arc(width / 2, height / 2, r, start, start + sweep);
        ctx.stroke();
        if (p > 0) {
            ctx.strokeStyle = tint;
            ctx.beginPath();
            ctx.arc(width / 2, height / 2, r, start, start + sweep * p);
            ctx.stroke();
        }
    }
}
