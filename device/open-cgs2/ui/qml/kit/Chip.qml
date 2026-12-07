import QtQuick 2.14

// A small pill with a dot of `tint`, for a state or a level.
Rectangle {
    id: chip
    property string text
    property color tint: Theme.accent
    property bool dot: true

    implicitWidth: row.implicitWidth + 32
    implicitHeight: 44
    radius: height / 2
    color: Qt.rgba(tint.r, tint.g, tint.b, 0.16)

    Row {
        id: row
        anchors.centerIn: parent
        spacing: 10
        Rectangle {
            visible: chip.dot
            anchors.verticalCenter: parent.verticalCenter
            width: 12
            height: 12
            radius: 6
            color: chip.tint
        }
        Label {
            role: "label"
            text: chip.text
            color: chip.tint
        }
    }
}
