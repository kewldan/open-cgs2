import QtQuick 2.14

// A row of a list: a title and an optional subtitle on the left, whatever is put inside it on the
// right (a Toggle, a Label, a Chip). With `pressable` it emits clicked.
Item {
    id: row
    property string title
    property string subtitle
    property bool pressable: false
    property bool divider: true
    default property alias trailing: slot.data
    signal clicked

    implicitWidth: 600
    implicitHeight: subtitle ? 104 : 88

    Rectangle {
        anchors.fill: parent
        color: Theme.outline
        opacity: area.pressed ? 0.6 : 0
    }
    MouseArea {
        id: area
        anchors.fill: parent
        enabled: row.pressable
        onClicked: row.clicked()
    }
    Column {
        anchors.left: parent.left
        anchors.leftMargin: Theme.margin - 8
        anchors.right: slot.left
        anchors.rightMargin: Theme.gap
        anchors.verticalCenter: parent.verticalCenter
        spacing: 4
        Label {
            width: parent.width
            role: "body"
            text: row.title
        }
        Label {
            width: parent.width
            visible: row.subtitle !== ""
            role: "caption"
            tone: "muted"
            text: row.subtitle
        }
    }
    Item {
        id: slot
        anchors.right: parent.right
        anchors.rightMargin: Theme.margin - 8
        anchors.verticalCenter: parent.verticalCenter
        width: childrenRect.width
        height: childrenRect.height
    }
    Rectangle {
        visible: row.divider
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.leftMargin: Theme.margin - 8
        anchors.right: parent.right
        height: 1
        color: Theme.outline
    }
}
