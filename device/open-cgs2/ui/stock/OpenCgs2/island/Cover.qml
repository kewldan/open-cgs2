import QtQuick 2.14
import QtGraphicalEffects 1.12

// The cover, rounded; spins slowly in the compact pill while it plays.
Item {
    property int size: 32
    property int radius: 16
    property bool spin: false
    property string source: ""
    width: size
    height: size
    Image {
        id: art
        anchors.fill: parent
        sourceSize: Qt.size(parent.size * 2, parent.size * 2)
        source: parent.source
        asynchronous: true
        visible: false
    }
    Rectangle {
        id: mask
        anchors.fill: parent
        radius: parent.radius
        visible: false
    }
    OpacityMask {
        anchors.fill: parent
        source: art
        maskSource: mask
        opacity: art.status === Image.Ready ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 300 } }
        RotationAnimator on rotation {
            from: 0
            to: 360
            duration: 12000
            loops: Animation.Infinite
            running: spin
        }
    }
    Rectangle {
        anchors.fill: parent
        radius: parent.radius
        color: "#1ed760"
        opacity: art.status === Image.Ready ? 0 : 0.3
    }
}
