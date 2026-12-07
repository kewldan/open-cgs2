import QtQuick 2.14
import "../kit"

// Each reading with its trend over the chosen span.
Item {
    property var air: ({})
    property var history: ({})
    readonly property var spans: ["3 h", "24 h", "7 d"]
    readonly property var rows: [
        { key: "co2", name: "CO<sub>2</sub>", unit: "ppm", decimals: 0 },
        { key: "temperature", name: "Temperature", unit: "°C", decimals: 1 },
        { key: "humidity", name: "Humidity", unit: "%", decimals: 0 },
        { key: "pm25", name: "PM2.5", unit: "µg/m³", decimals: 0 }
    ]

    Label {
        x: Theme.margin
        y: 4
        height: 64
        role: "headline"
        text: "Air"
    }
    Segmented {
        id: span
        anchors.right: parent.right
        anchors.rightMargin: Theme.margin
        y: 4
        width: 300
        model: spans
    }
    Column {
        x: Theme.margin
        y: 88
        width: parent.width - 2 * Theme.margin
        spacing: 12
        Repeater {
            model: rows
            Surface {
                width: parent.width
                height: 112
                readonly property var series: (history[modelData.key] || []).slice(-[36, 72, 144][span.currentIndex])
                Column {
                    x: 24
                    anchors.verticalCenter: parent.verticalCenter
                    width: 200
                    Label { role: "caption"; tone: "muted"; text: modelData.name }
                    Row {
                        spacing: 6
                        Label {
                            id: value
                            role: "title"
                            font.pixelSize: 44
                            font.family: Theme.numbers
                            text: air[modelData.key] === undefined || air[modelData.key] === null ? "–" : Number(air[modelData.key]).toFixed(modelData.decimals)
                        }
                        Label { anchors.baseline: value.baseline; role: "caption"; tone: "muted"; text: modelData.unit }
                    }
                }
                Sparkline {
                    anchors.right: parent.right
                    anchors.rightMargin: 24
                    anchors.verticalCenter: parent.verticalCenter
                    width: 380
                    height: 72
                    values: series
                    tint: Theme.level(modelData.key, air[modelData.key]) >= 0 ? Theme.levelColor(modelData.key, air[modelData.key]) : Theme.accent
                }
            }
        }
    }
}
