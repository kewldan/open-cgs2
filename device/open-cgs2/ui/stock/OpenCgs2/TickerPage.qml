import QtQuick 2.14
import Qing.Controls 1.0

// A page of prices in the stock screen's cards: the selected one big with its trend over
// `period`, the others small below; tapping a small one brings it up. The big number counts to
// each new price, the trend line sweeps in from the left, and a change of selection crossfades.
Item {
    id: page
    // Tickers: {symbol, name, unit, value, change, changeText, history}, as Market gives them.
    property var items: []
    property string period: ""
    property bool live: false
    property int selected: 0
    property int shown: 0
    readonly property var current: items.length > shown ? items[shown] : null
    readonly property var others: {
        var out = [];
        for (var i = 0; i < items.length; i++)
            if (i !== shown)
                out.push({ index: i, item: items[i] });
        return out;
    }

    implicitWidth: 720
    implicitHeight: 720

    function restore() {}

    function trendColor(t) {
        return !t || t.change === 0 || isNaN(t.value) ? "#ffffff" : t.change > 0 ? "#00d55b" : "#ff4b4b";
    }
    function format(v) {
        if (v === undefined || isNaN(v))
            return "--";
        var d = v >= 1000 ? 0 : v >= 10 ? 2 : 4;
        var parts = v.toFixed(d).split("."), whole = parts[0], out = "";
        while (whole.length > 3) {
            out = "," + whole.slice(-3) + out;
            whole = whole.slice(0, -3);
        }
        parts[0] = whole + out;
        return parts.join(".");
    }

    onSelectedChanged: if (selected !== shown) swap.restart()
    // A trend that comes after the page is shown sweeps in too.
    readonly property bool hasTrend: current !== null && current.history.length > 1
    onHasTrendChanged: if (hasTrend && !swap.running) reveal.restart()

    SequentialAnimation {
        id: swap
        NumberAnimation { target: main; property: "opacity"; to: 0; duration: 120; easing.type: Easing.InQuad }
        ScriptAction { script: { page.shown = page.selected; reveal.restart(); } }
        ParallelAnimation {
            NumberAnimation { target: main; property: "opacity"; to: 1; duration: 260; easing.type: Easing.OutCubic }
            NumberAnimation { target: main; property: "shift"; from: 24; to: 0; duration: 360; easing.type: Easing.OutCubic }
        }
    }

    // The selected ticker.
    Item {
        id: main
        property real shift: 0
        x: 30
        y: 112
        width: 660
        height: 388

        Rectangle {
            anchors.fill: parent
            radius: 20
            color: page.trendColor(page.current)
            opacity: 0.12
            Behavior on color { ColorAnimation { duration: 300 } }
        }
        Rectangle {
            id: line
            x: 20
            y: 24
            width: 18
            height: 130
            radius: 9
            color: page.trendColor(page.current)
            Behavior on color { ColorAnimation { duration: 300 } }
        }

        Item {
            anchors.fill: parent
            transform: Translate { y: main.shift }

            QNumber {
                id: price
                property real shownValue: page.current ? page.current.value : NaN
                Behavior on shownValue {
                    enabled: !isNaN(price.shownValue)
                    NumberAnimation { duration: 700; easing.type: Easing.OutCubic }
                }
                x: 58
                y: 6
                height: 150
                verticalAlignment: Text.AlignVCenter
                font.pixelSize: 140
                text: page.format(shownValue)
            }
            QText {
                anchors.right: parent.right
                anchors.rightMargin: 24
                y: 26
                font.pixelSize: 36
                font.weight: Font.Medium
                text: page.current ? page.current.symbol : ""
            }
            QText {
                anchors.right: parent.right
                anchors.rightMargin: 24
                y: 72
                width: 220
                horizontalAlignment: Text.AlignRight
                font.pixelSize: 24
                opacity: 0.5
                text: page.current ? (page.current.name || page.current.unit) : ""
            }
            QText {
                x: 58
                y: 160
                font.pixelSize: 32
                color: page.trendColor(page.current)
                text: page.current && page.current.changeText ? page.current.changeText : (page.live ? "" : qsTr("Waiting for network..."))
            }

            // The trend, uncovered from the left on each new selection.
            Item {
                id: chart
                x: 20
                y: 214
                width: 620 * revealed
                height: 150
                clip: true
                property real revealed: 0
                Spark {
                    width: 620
                    height: chart.height
                    values: page.current ? page.current.history : []
                    tint: page.trendColor(page.current)
                }
            }
            QText {
                anchors.right: parent.right
                anchors.rightMargin: 24
                y: 166
                font.pixelSize: 24
                opacity: 0.35
                text: page.period
            }
        }
    }

    NumberAnimation {
        id: reveal
        target: chart
        property: "revealed"
        from: 0
        to: 1
        duration: 900
        easing.type: Easing.OutCubic
    }
    Component.onCompleted: reveal.start()

    // The others, small, as the stock screen's small cards.
    Row {
        x: 30
        y: 530
        spacing: 30
        Repeater {
            model: page.others
            delegate: Item {
                id: card
                readonly property var t: modelData.item
                readonly property bool narrow: width < 300
                width: (660 - 30 * (page.others.length - 1)) / Math.max(1, page.others.length)
                height: 160
                scale: tap.pressed ? 0.96 : 1
                Behavior on scale { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }

                Rectangle {
                    anchors.fill: parent
                    radius: 20
                    color: page.trendColor(card.t)
                    opacity: 0.2
                }
                Rectangle {
                    x: 20
                    y: 20
                    width: 18
                    height: 60
                    radius: 9
                    color: page.trendColor(card.t)
                }
                QNumber {
                    x: 58
                    y: 20
                    height: 60
                    verticalAlignment: Text.AlignVCenter
                    font.pixelSize: card.narrow ? 46 : 60
                    text: page.format(card.t.value)
                }
                QText {
                    anchors.right: parent.right
                    anchors.rightMargin: 20
                    y: 15
                    font.pixelSize: 24
                    font.weight: Font.Medium
                    opacity: 0.6
                    text: card.t.symbol
                }
                QText {
                    id: change
                    x: 20
                    anchors.verticalCenter: spark.verticalCenter
                    font.pixelSize: 24
                    color: page.trendColor(card.t)
                    text: card.t.changeText || ""
                }
                // The trend after the change, never under it: its own width where there is room,
                // what is left otherwise, and gone when that is too little to read.
                Spark {
                    id: spark
                    readonly property real room: card.width - 20 - (change.x + change.implicitWidth + 16)
                    anchors.right: parent.right
                    anchors.rightMargin: 20
                    y: 96
                    width: Math.max(0, Math.min(card.narrow ? 70 : 120, room))
                    visible: width >= 40
                    height: 44
                    lineWidth: 3
                    values: card.t.history
                    tint: page.trendColor(card.t)
                }
                MouseArea {
                    id: tap
                    anchors.fill: parent
                    onClicked: page.selected = modelData.index
                }
            }
        }
    }
}
