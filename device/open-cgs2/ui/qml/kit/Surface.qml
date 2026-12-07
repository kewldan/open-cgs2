import QtQuick 2.14

// A rounded card. With `pressable` it darkens while held and emits clicked.
Rectangle {
    id: card
    property bool pressable: false
    property bool raised: false
    readonly property alias pressed: area.pressed
    signal clicked

    radius: Theme.radius
    color: area.pressed ? Theme.outline : raised ? Theme.surfaceHigh : Theme.surface
    Behavior on color { ColorAnimation { duration: Theme.animation } }

    MouseArea {
        id: area
        anchors.fill: parent
        enabled: card.pressable
        onClicked: card.clicked()
    }
}
