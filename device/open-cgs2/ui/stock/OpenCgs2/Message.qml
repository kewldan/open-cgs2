import QtQuick 2.14
import Qing.Controls 1.0

// A message from the control panel, over everything, until its time is up or a tap.
Item {
    id: message
    property string text: ""
    property bool shown: false
    visible: card.opacity > 0

    function show(t, seconds) {
        text = t;
        shown = true;
        away.interval = seconds * 1000;
        away.restart();
    }

    Timer {
        id: away
        onTriggered: message.shown = false
    }
    Rectangle {
        anchors.fill: parent
        color: "#000000"
        opacity: card.opacity * 0.75
    }
    MouseArea {
        anchors.fill: parent
        enabled: message.shown
        onClicked: message.shown = false
    }
    Rectangle {
        id: card
        anchors.centerIn: parent
        width: 620
        height: Math.max(220, label.height + 110)
        radius: 44
        color: "#1c1c1e"
        opacity: message.shown ? 1 : 0
        scale: message.shown ? 1 : 0.9
        Behavior on opacity { NumberAnimation { duration: 220 } }
        Behavior on scale { NumberAnimation { duration: 320; easing.type: Easing.OutBack } }
        QText {
            id: label
            anchors.centerIn: parent
            width: parent.width - 80
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            font.weight: Font.Medium
            font.pixelSize: message.text.length > 120 ? 32 : message.text.length > 50 ? 40 : 52
            text: message.text
        }
    }
}
