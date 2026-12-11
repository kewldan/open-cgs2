import QtQuick 2.14

// Four green bars that dance while the music plays and lie low while it is paused.
Row {
    property bool playing: false
    spacing: 4
    height: 26
    Repeater {
        model: 4
        Rectangle {
            id: bar
            anchors.bottom: parent.bottom
            width: 5
            radius: 2.5
            color: "#1ed760"
            height: 5
            SequentialAnimation on height {
                running: playing
                loops: Animation.Infinite
                NumberAnimation { to: 8 + (index * 7) % 18; duration: 210 + index * 45; easing.type: Easing.InOutSine }
                NumberAnimation { to: 26 - (index * 5) % 12; duration: 260 + index * 30; easing.type: Easing.InOutSine }
                NumberAnimation { to: 6 + (index * 11) % 14; duration: 190 + index * 55; easing.type: Easing.InOutSine }
                onRunningChanged: if (!running) bar.height = 5
            }
        }
    }
}
