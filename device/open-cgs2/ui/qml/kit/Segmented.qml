import QtQuick 2.14

// One choice out of a few, side by side.
Rectangle {
    id: control
    property var model: []
    property int currentIndex: 0
    signal activated(int index)

    implicitWidth: 120 * model.length
    implicitHeight: 64
    radius: height / 2
    color: Theme.surfaceHigh

    Rectangle {
        width: (control.width - 8) / Math.max(1, control.model.length)
        height: control.height - 8
        y: 4
        x: 4 + width * control.currentIndex
        radius: height / 2
        color: Theme.accent
        Behavior on x { NumberAnimation { duration: Theme.animation; easing.type: Easing.OutCubic } }
    }
    Row {
        anchors.fill: parent
        anchors.margins: 4
        Repeater {
            model: control.model
            Item {
                width: (control.width - 8) / control.model.length
                height: parent.height
                Label {
                    anchors.centerIn: parent
                    role: "label"
                    text: modelData
                    color: index === control.currentIndex ? Theme.textOnAccent : Theme.muted
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: {
                        control.currentIndex = index;
                        control.activated(index);
                    }
                }
            }
        }
    }
}
