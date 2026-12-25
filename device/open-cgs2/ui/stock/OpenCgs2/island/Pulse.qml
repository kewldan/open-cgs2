import QtQuick 2.14

// A dot that takes a breath every 6 seconds: one that never rests keeps the whole window drawn 60
// times a second for as long as it is on show.
Item {
    id: pulse
    property int size: 14
    property color color: "#ffc22d"
    property bool live: true
    width: size
    height: size
    Rectangle {
        id: halo
        anchors.centerIn: parent
        width: parent.size
        height: parent.size
        radius: width / 2
        color: parent.color
        opacity: 0
        ParallelAnimation {
            id: breath
            NumberAnimation { target: halo; property: "scale"; from: 1; to: 2.2; duration: 1400; easing.type: Easing.OutCubic }
            NumberAnimation { target: halo; property: "opacity"; from: 0.6; to: 0; duration: 1400; easing.type: Easing.OutCubic }
        }
        Timer {
            interval: 6000
            running: pulse.live && !uiPrefs.swiping
            repeat: true
            triggeredOnStart: true
            onTriggered: breath.restart()
        }
    }
    Rectangle {
        anchors.centerIn: parent
        width: parent.size
        height: parent.size
        radius: width / 2
        color: parent.color
    }
}
