import QtQuick 2.14

// A reading on a card: its name, value and unit, with a bar in its level's colour.
Surface {
    id: tile
    property string name
    property string key
    property var value
    property string unit
    property int decimals: 0

    implicitWidth: 200
    implicitHeight: 168

    Label {
        x: Theme.gap + 4
        y: Theme.gap
        role: "caption"
        tone: "muted"
        text: tile.name
    }
    Row {
        x: Theme.gap + 4
        anchors.bottom: bar.top
        anchors.bottomMargin: 6
        spacing: 6
        Label {
            id: number
            role: "number"
            text: tile.value === undefined || tile.value === null ? "–" : Number(tile.value).toFixed(tile.decimals)
        }
        Label {
            anchors.baseline: number.baseline
            role: "caption"
            tone: "muted"
            text: tile.unit
        }
    }
    Rectangle {
        id: bar
        x: Theme.gap + 4
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Theme.gap + 4
        width: 40
        height: 6
        radius: 3
        color: Theme.levelColor(tile.key, tile.value)
    }
}
