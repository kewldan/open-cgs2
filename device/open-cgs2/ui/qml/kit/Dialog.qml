import QtQuick 2.14

// A question over a dimmed screen. Put it last in the window and call open(); `accepted` or
// `rejected` fires when a button or the dimmed area closes it.
Item {
    id: dialog
    property string title
    property string text
    property string acceptText: "OK"
    property string rejectText: "Cancel"
    property string acceptKind: "filled"
    signal accepted
    signal rejected

    function open() { visible = true; }
    function close() { visible = false; }

    anchors.fill: parent
    visible: false
    opacity: visible ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: Theme.animation } }

    Rectangle {
        anchors.fill: parent
        color: "#000000"
        opacity: 0.6
    }
    MouseArea {
        anchors.fill: parent
        onClicked: { dialog.close(); dialog.rejected(); }
    }
    Surface {
        anchors.centerIn: parent
        width: parent.width - 2 * Theme.margin - 32
        height: body.implicitHeight + 2 * Theme.margin
        raised: true
        MouseArea { anchors.fill: parent }
        Column {
            id: body
            anchors.fill: parent
            anchors.margins: Theme.margin
            spacing: Theme.gap
            Label {
                width: parent.width
                role: "title"
                text: dialog.title
            }
            Label {
                width: parent.width
                role: "body"
                tone: "muted"
                text: dialog.text
                wrapMode: Text.WordWrap
                elide: Text.ElideNone
            }
            Item { width: 1; height: Theme.unit }
            Row {
                anchors.right: parent.right
                spacing: Theme.gap
                Button {
                    kind: "ghost"
                    text: dialog.rejectText
                    onClicked: { dialog.close(); dialog.rejected(); }
                }
                Button {
                    kind: dialog.acceptKind
                    text: dialog.acceptText
                    onClicked: { dialog.close(); dialog.accepted(); }
                }
            }
        }
    }
}
