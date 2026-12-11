import QtQuick 2.14

// The update's mark: a turning arc while it works, a tick or a cross when it is over.
Item {
    property int size: 30
    property string phase: ""
    property color accent: "#2d9bff"
    readonly property bool busy: ["downloading", "installing", "restarting"].indexOf(phase) >= 0
    width: size
    height: size
    Canvas {
        id: arc
        anchors.fill: parent
        visible: busy
        onPaint: {
            var c = getContext("2d");
            c.reset();
            c.lineWidth = Math.max(3, size / 10);
            c.lineCap = "round";
            c.strokeStyle = accent;
            c.beginPath();
            c.arc(size / 2, size / 2, size / 2 - c.lineWidth, 0, Math.PI * 1.4);
            c.stroke();
        }
        RotationAnimator on rotation {
            from: 0
            to: 360
            duration: 900
            loops: Animation.Infinite
            running: arc.visible
        }
    }
    Rectangle {
        anchors.fill: parent
        radius: size / 2
        color: accent
        visible: !busy
        scale: visible ? 1 : 0.3
        Behavior on scale { NumberAnimation { duration: 420; easing.type: Easing.OutBack; easing.overshoot: 2 } }
        Canvas {
            id: mark
            anchors.fill: parent
            property real drawn: parent.visible ? 1 : 0
            Behavior on drawn { NumberAnimation { duration: 360; easing.type: Easing.OutCubic } }
            onDrawnChanged: requestPaint()
            onPaint: {
                var c = getContext("2d"), s = size;
                c.reset();
                c.lineWidth = Math.max(3, s / 9);
                c.lineCap = "round";
                c.lineJoin = "round";
                c.strokeStyle = "#000000";
                c.beginPath();
                if (phase === "failed") {
                    c.moveTo(s * 0.34, s * 0.34);
                    c.lineTo(s * 0.34 + s * 0.32 * drawn, s * 0.34 + s * 0.32 * drawn);
                    c.moveTo(s * 0.66, s * 0.34);
                    c.lineTo(s * 0.66 - s * 0.32 * drawn, s * 0.34 + s * 0.32 * drawn);
                } else {
                    // A tick, drawn along its two strokes.
                    var a = [s * 0.28, s * 0.52], b = [s * 0.44, s * 0.68], e = [s * 0.74, s * 0.36];
                    var first = Math.min(1, drawn / 0.4), second = Math.max(0, (drawn - 0.4) / 0.6);
                    c.moveTo(a[0], a[1]);
                    c.lineTo(a[0] + (b[0] - a[0]) * first, a[1] + (b[1] - a[1]) * first);
                    if (second > 0)
                        c.lineTo(b[0] + (e[0] - b[0]) * second, b[1] + (e[1] - b[1]) * second);
                }
                c.stroke();
            }
        }
    }
    onPhaseChanged: { arc.requestPaint(); mark.requestPaint(); }
    onAccentChanged: arc.requestPaint()
}
