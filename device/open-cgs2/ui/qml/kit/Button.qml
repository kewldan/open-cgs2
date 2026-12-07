import QtQuick 2.14

// A labelled button: `filled` for the main action, `tonal` for the others, `ghost` for the least,
// `danger` for one that cannot be undone.
Rectangle {
    id: button
    property string text
    property string kind: "tonal"
    signal clicked

    readonly property color fill: kind === "filled" ? Theme.accent : kind === "danger" ? Theme.danger : kind === "ghost" ? "transparent" : Theme.surfaceHigh
    implicitWidth: Math.max(Theme.touch * 2, label.implicitWidth + 2 * Theme.margin)
    implicitHeight: Theme.touch
    radius: height / 2
    color: fill
    border.width: kind === "ghost" ? 2 : 0
    border.color: Theme.outline
    opacity: enabled ? 1 : 0.4
    scale: area.pressed ? 0.96 : 1
    Behavior on scale { NumberAnimation { duration: 90 } }

    Rectangle {
        anchors.fill: parent
        radius: parent.radius
        color: "#ffffff"
        opacity: area.pressed ? 0.12 : 0
    }
    Label {
        id: label
        anchors.centerIn: parent
        role: "label"
        text: button.text
        color: button.kind === "filled" || button.kind === "danger" ? Theme.textOnAccent : button.kind === "ghost" ? Theme.muted : Theme.text
    }
    MouseArea {
        id: area
        anchors.fill: parent
        onClicked: button.clicked()
    }
}
