import QtQuick 2.14
import "../kit"

// CO₂ on a gauge, with the level in words, and the other readings below.
Item {
    property var air: ({})
    readonly property int co2Level: Theme.level("co2", air.co2)

    Ring {
        id: ring
        anchors.horizontalCenter: parent.horizontalCenter
        y: 8
        width: 380
        height: 380
        from: 400
        to: 2000
        value: air.co2 || 400
        tint: Theme.levelColor("co2", air.co2)
    }
    Column {
        anchors.centerIn: ring
        anchors.verticalCenterOffset: 10
        spacing: 12
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            role: "caption"
            tone: "muted"
            text: "CO<sub>2</sub> · ppm"
        }
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            role: "display"
            text: air.co2 === undefined || air.co2 === null ? "–" : air.co2
        }
        Chip {
            anchors.horizontalCenter: parent.horizontalCenter
            text: co2Level < 0 ? "Warming up" : Theme.levelNames[co2Level]
            tint: Theme.levelColor("co2", air.co2)
        }
    }
    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 8
        spacing: Theme.gap
        Reading { width: 150; name: "Temp"; key: "temperature"; value: air.temperature; unit: "°C"; decimals: 1 }
        Reading { width: 150; name: "Humidity"; key: "humidity"; value: air.humidity; unit: "%" }
        Reading { width: 150; name: "eTVOC"; key: "tvoc"; value: air.tvoc; unit: "" }
        Reading { width: 150; name: "PM2.5"; key: "pm25"; value: air.pm25; unit: "µg" }
    }
}
