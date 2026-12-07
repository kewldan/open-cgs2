import QtQuick 2.14

// The top line: the time, Wi-Fi strength (0 to 4 bars, -1 for none) and the battery.
Item {
    id: bar
    property date now: new Date()
    property int wifi: 3
    property var battery
    property bool charging: false

    implicitWidth: 720
    implicitHeight: 64

    Label {
        anchors.left: parent.left
        anchors.leftMargin: Theme.margin
        anchors.verticalCenter: parent.verticalCenter
        role: "label"
        text: Qt.formatTime(bar.now, "HH:mm")
    }
    Row {
        anchors.right: parent.right
        anchors.rightMargin: Theme.margin
        anchors.verticalCenter: parent.verticalCenter
        spacing: 18

        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: 4
            visible: bar.wifi >= 0
            Repeater {
                model: 4
                Rectangle {
                    anchors.bottom: parent.bottom
                    width: 6
                    height: 8 + index * 6
                    radius: 2
                    color: index < bar.wifi ? Theme.text : Theme.faint
                }
            }
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            visible: bar.battery !== undefined && bar.battery !== null
            role: "label"
            text: Math.round(bar.battery) + "%"
        }
        Item {
            anchors.verticalCenter: parent.verticalCenter
            width: 44
            height: 22
            visible: bar.battery !== undefined && bar.battery !== null
            Rectangle {
                width: 40
                height: 22
                radius: 5
                color: "transparent"
                border.width: 2
                border.color: Theme.muted
                Rectangle {
                    x: 4
                    y: 4
                    height: parent.height - 8
                    width: Math.max(2, (parent.width - 8) * Math.min(100, bar.battery || 0) / 100)
                    radius: 2
                    color: bar.charging ? Theme.levelColors[0] : bar.battery <= 15 ? Theme.danger : Theme.text
                }
            }
            Rectangle {
                x: 41
                y: 7
                width: 3
                height: 8
                radius: 1
                color: Theme.muted
            }
        }
    }
}
