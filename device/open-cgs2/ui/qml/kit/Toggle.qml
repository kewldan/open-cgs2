import QtQuick 2.14

// An on/off switch.
Item {
    id: toggle
    property bool checked
    signal toggled(bool checked)

    implicitWidth: 96
    implicitHeight: Theme.touch
    opacity: enabled ? 1 : 0.4

    Rectangle {
        id: track
        anchors.centerIn: parent
        width: 88
        height: 48
        radius: height / 2
        color: toggle.checked ? Theme.accent : Theme.outline
        Behavior on color { ColorAnimation { duration: Theme.animation } }

        Rectangle {
            width: 38
            height: 38
            radius: width / 2
            y: 5
            x: toggle.checked ? track.width - width - 5 : 5
            color: "#ffffff"
            Behavior on x { NumberAnimation { duration: Theme.animation; easing.type: Easing.OutCubic } }
        }
    }
    MouseArea {
        anchors.fill: parent
        onClicked: {
            toggle.checked = !toggle.checked;
            toggle.toggled(toggle.checked);
        }
    }
}
