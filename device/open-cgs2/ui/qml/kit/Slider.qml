import QtQuick 2.14

// A horizontal slider from `from` to `to`; `moved` fires while it is dragged.
Item {
    id: slider
    property real from: 0
    property real to: 1
    property real value: 0.5
    property real step: 0
    readonly property real position: to === from ? 0 : (value - from) / (to - from)
    signal moved(real value)

    implicitWidth: 400
    implicitHeight: Theme.touch
    opacity: enabled ? 1 : 0.4

    Rectangle {
        id: track
        anchors.verticalCenter: parent.verticalCenter
        x: knob.width / 2
        width: parent.width - knob.width
        height: 12
        radius: height / 2
        color: Theme.outline

        Rectangle {
            width: track.width * slider.position
            height: parent.height
            radius: parent.radius
            color: Theme.accent
        }
    }
    Rectangle {
        id: knob
        width: 44
        height: 44
        radius: width / 2
        anchors.verticalCenter: parent.verticalCenter
        x: track.width * slider.position
        color: "#ffffff"
        scale: area.pressed ? 1.15 : 1
        Behavior on scale { NumberAnimation { duration: 90 } }
    }
    MouseArea {
        id: area
        anchors.fill: parent
        preventStealing: true
        function set(mx) {
            var p = Math.max(0, Math.min(1, (mx - track.x) / track.width));
            var v = slider.from + p * (slider.to - slider.from);
            if (slider.step > 0)
                v = Math.round(v / slider.step) * slider.step;
            if (v !== slider.value) {
                slider.value = v;
                slider.moved(v);
            }
        }
        onPressed: set(mouse.x)
        onPositionChanged: set(mouse.x)
    }
}
