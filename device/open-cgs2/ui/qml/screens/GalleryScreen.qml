import QtQuick 2.14
import "../kit"

// Every kit item once, for checking the look on a device.
Flickable {
    contentHeight: column.height + 40
    clip: true
    flickableDirection: Flickable.VerticalFlick
    boundsBehavior: Flickable.StopAtBounds

    Column {
        id: column
        x: Theme.margin
        width: parent.width - 2 * Theme.margin
        spacing: 20

        Label { height: 64; role: "headline"; text: "Kit" }

        Row {
            spacing: 20
            Label { role: "number"; text: "1234" }
            Column {
                anchors.verticalCenter: parent.verticalCenter
                Label { role: "title"; text: "Title" }
                Label { role: "body"; text: "Body text" }
                Label { role: "caption"; tone: "muted"; text: "Caption, muted" }
            }
        }
        Flow {
            width: parent.width
            spacing: 12
            Button { kind: "filled"; text: "Filled" }
            Button { kind: "tonal"; text: "Tonal" }
            Button { kind: "ghost"; text: "Ghost" }
            Button { kind: "danger"; text: "Danger" }
            Button { kind: "tonal"; text: "Disabled"; enabled: false }
        }
        Flow {
            width: parent.width
            spacing: 12
            Repeater {
                model: 4
                Chip { text: Theme.levelNames[index]; tint: Theme.levelColors[index] }
            }
            Chip { text: "Accent" }
            Chip { text: "No dot"; dot: false; tint: Theme.muted }
        }
        Row {
            spacing: 24
            Toggle { checked: true }
            Toggle { checked: false }
            Segmented { width: 330; model: ["Day", "Week", "Month"] }
        }
        Slider { width: parent.width; value: 0.35 }
        Row {
            spacing: Theme.gap
            Surface {
                width: 200
                height: 200
                Ring { anchors.centerIn: parent; width: 160; height: 160; thickness: 16; value: 0.66; tint: Theme.levelColors[1] }
                Label { anchors.centerIn: parent; role: "number"; font.pixelSize: 56; text: "66" }
            }
            Surface {
                width: parent.parent.width - 200 - Theme.gap
                height: 200
                Sparkline {
                    anchors.fill: parent
                    anchors.margins: 24
                    values: [3, 4, 3.5, 5, 6, 5.5, 7, 6.2, 8, 7.5, 9, 8.6]
                }
            }
        }
        Surface {
            width: parent.width
            height: rows.height
            Column {
                id: rows
                width: parent.width
                ListRow { width: parent.width; title: "List row"; subtitle: "With a toggle"; Toggle { checked: true } }
                ListRow { width: parent.width; title: "Pressable row"; pressable: true; divider: false; Label { tone: "muted"; text: "›"; font.pixelSize: 40 } }
            }
        }
        Row {
            spacing: Theme.gap
            Reading { width: 200; name: "CO<sub>2</sub>"; key: "co2"; value: 640; unit: "ppm" }
            Reading { width: 200; name: "PM2.5"; key: "pm25"; value: 41; unit: "µg" }
            Reading { width: 200; name: "Noise"; value: null; unit: "dB" }
        }
    }
}
