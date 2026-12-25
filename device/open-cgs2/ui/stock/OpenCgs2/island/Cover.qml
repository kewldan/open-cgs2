import QtQuick 2.14
import QtGraphicalEffects 1.12

// The cover, rounded and turned to `angle`: the compact pill turns it slowly while it plays.
Item {
    property int size: 32
    property int radius: 16
    property real angle: 0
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
        rotation: parent.angle
    }
    Rectangle {
        anchors.fill: parent
        radius: parent.radius
        color: "#1ed760"
        opacity: art.status === Image.Ready ? 0 : 0.3
    }
}
