import QtQuick 2.14

// A dot that breathes.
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
        SequentialAnimation on scale {
            running: pulse.live
            loops: Animation.Infinite
            NumberAnimation { from: 1; to: 2.2; duration: 1400; easing.type: Easing.OutCubic }
        }
        SequentialAnimation on opacity {
            running: pulse.live
            loops: Animation.Infinite
            NumberAnimation { from: 0.6; to: 0; duration: 1400; easing.type: Easing.OutCubic }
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
