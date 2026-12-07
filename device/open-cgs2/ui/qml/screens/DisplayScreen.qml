import QtQuick 2.14
import "../kit"

// Settings as a list: what the screen's options would look like. Nothing here is saved.
Item {
    id: page
    signal restart

    Label {
        x: Theme.margin
        y: 4
        height: 64
        role: "headline"
        text: "Display"
    }
    Surface {
        x: Theme.margin
        y: 88
        width: parent.width - 2 * Theme.margin
        height: list.height
        Column {
            id: list
            width: parent.width
            ListRow {
                width: parent.width
                title: "Auto brightness"
                subtitle: "Follow the room's light"
                Toggle { id: auto; checked: true }
            }
            Item {
                width: parent.width
                height: 96
                opacity: auto.checked ? 0.4 : 1
                Label {
                    x: Theme.margin - 8
                    anchors.verticalCenter: parent.verticalCenter
                    role: "body"
                    text: "Level"
                }
                Slider {
                    anchors.right: parent.right
                    anchors.rightMargin: Theme.margin - 8
                    anchors.verticalCenter: parent.verticalCenter
                    width: 380
                    enabled: !auto.checked
                    value: 0.6
                }
            }
            ListRow {
                width: parent.width
                title: "Off on battery after"
                Segmented {
                    width: 300
                    model: ["1 m", "5 m", "Never"]
                    currentIndex: 1
                }
            }
            ListRow {
                width: parent.width
                title: "Dark at night"
                subtitle: "00:00 – 08:00"
                divider: false
                Toggle { checked: true }
            }
        }
    }
    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 8
        spacing: Theme.gap
        Button { kind: "tonal"; text: "Calibrate CO<sub>2</sub>" }
        Button { kind: "danger"; text: "Restart"; onClicked: page.restart() }
    }
}
