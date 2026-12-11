import QtQuick 2.14
import Qing.Controls 1.0

// The status bar's battery, in place of the stock percentage and picture (patched into
// Main/Header/HeaderBar.qml by stockui): the charge as a number inside it. A solid white battery
// with a dark number; green with a white number and a bolt while charging; at 20% and below grey,
// with the charge as a red sliver from the left.
Item {
    id: battery
    readonly property int charge: Math.max(0, Math.min(100, batteryManager.capacity || 0))
    readonly property bool charging: batteryManager.isCharging === true
    readonly property bool low: !charging && charge <= 20
    readonly property color body: charging ? "#34c759" : low ? "#8e8e93" : "#ffffff"
    readonly property color ink: charging || low ? "#ffffff" : "#333333"

    Item {
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        width: shell.width + 6
        height: shell.height

        Rectangle {
            id: shell
            width: 62
            height: 30
            radius: 9
            color: battery.body
            Behavior on color { ColorAnimation { duration: 300 } }

            // The red sliver of a low battery: a rounded red shell cut straight at the charge.
            Item {
                visible: battery.low
                width: Math.max(8, shell.width * battery.charge / 100)
                height: parent.height
                clip: true
                Rectangle {
                    width: shell.width
                    height: shell.height
                    radius: shell.radius
                    color: "#ff3b30"
                }
            }
            Row {
                anchors.centerIn: parent
                spacing: 1
                QText {
                    anchors.verticalCenter: parent.verticalCenter
                    font.pixelSize: battery.charge === 100 && battery.charging ? 20 : 22
                    font.weight: Font.Medium
                    color: battery.ink
                    text: battery.charge
                }
                Canvas {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: battery.charging
                    width: 11
                    height: 20
                    onPaint: {
                        var c = getContext("2d");
                        c.reset();
                        c.fillStyle = "#ffffff";
                        c.beginPath();
                        c.moveTo(7, 0);
                        c.lineTo(0, 11.5);
                        c.lineTo(5, 11.5);
                        c.lineTo(3.5, 20);
                        c.lineTo(11, 8);
                        c.lineTo(6, 8);
                        c.closePath();
                        c.fill();
                    }
                }
            }
        }
        // The cap, in the shell's colour.
        Rectangle {
            anchors.left: shell.right
            anchors.leftMargin: 2
            anchors.verticalCenter: shell.verticalCenter
            width: 4
            height: 10
            radius: 2
            color: battery.body
        }
    }
}
