import QtQuick 2.14

// One face: fades and grows in once the pill has started to change, fades and shrinks out.
Item {
    property bool active: false
    anchors.fill: parent
    opacity: active ? 1 : 0
    scale: active ? 1 : 0.86
    visible: opacity > 0.01
    Behavior on opacity {
        SequentialAnimation {
            PauseAnimation { duration: active ? 90 : 0 }
            NumberAnimation { duration: active ? 260 : 120; easing.type: Easing.OutCubic }
        }
    }
    Behavior on scale { NumberAnimation { duration: 380; easing.type: Easing.OutBack; easing.overshoot: 1.4 } }
}
