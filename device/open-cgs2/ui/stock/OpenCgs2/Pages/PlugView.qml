import QtQuick 2.14
import Qing.Controls 1.0

// The smart plug: one big button once paired, and before that a keypad for the plug's 11-digit
// setup code. `plug serve` does the work: it reads /run/open-cgs2/plug-cmd and answers in
// /run/open-cgs2/plug.json.
Item {
    id: page
    implicitWidth: 720
    implicitHeight: 720

    // {paired, name, online, on} or, while pairing, {paired: false, pairing | error}.
    property var plug: ({ paired: false })
    property string code: ""
    property bool busy: plug.pairing !== undefined
    // What a tap asked for until the plug confirms it.
    property var wanted: null
    readonly property bool on: wanted !== null ? wanted : plug.on === true

    function restore() {}

    function command(text) {
        var x = new XMLHttpRequest();
        x.open("PUT", "file:///run/open-cgs2/plug-cmd");
        x.send(text);
    }

    // The answer last taken: the same one again changes nothing on the page.
    property string last: ""
    function poll() {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE || (x.responseText === page.last && page.wanted === null))
                return;
            page.last = x.responseText;
            try {
                var v = JSON.parse(x.responseText);
                if (page.wanted !== null && v.on === page.wanted)
                    page.wanted = null;
                page.plug = v;
            } catch (e) {}
        };
        x.open("GET", "file:///run/open-cgs2/plug.json");
        x.send();
    }

    // Only while the page is on the screen; the first answer comes as it slides in.
    Timer {
        interval: 500
        running: page.visible
        repeat: true
        triggeredOnStart: true
        onTriggered: page.poll()
    }
    Timer {
        id: giveUp
        interval: 6000
        onTriggered: page.wanted = null
    }

    // Paired: the switch.
    Item {
        anchors.fill: parent
        visible: page.plug.paired === true
        QText {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 90
            font.pixelSize: 40
            font.weight: Font.Medium
            text: page.plug.name || "Plug"
        }
        Rectangle {
            id: glow
            anchors.centerIn: button
            width: button.width + 80
            height: width
            radius: width / 2
            color: "#ffc22d"
            opacity: page.on ? 0.18 : 0
            scale: page.on ? 1 : 0.8
            Behavior on opacity { NumberAnimation { duration: 400 } }
            Behavior on scale { NumberAnimation { duration: 500; easing.type: Easing.OutBack } }
        }
        Rectangle {
            id: button
            anchors.horizontalCenter: parent.horizontalCenter
            y: 170
            width: 280
            height: 280
            radius: 140
            color: page.on ? "#ffc22d" : "#262626"
            opacity: page.plug.online ? 1 : 0.4
            scale: tap.pressed ? 0.94 : 1
            Behavior on color { ColorAnimation { duration: 300 } }
            Behavior on scale { NumberAnimation { duration: 150; easing.type: Easing.OutQuad } }
            // A power symbol: an open ring and a bar.
            Canvas {
                id: symbol
                anchors.centerIn: parent
                width: 120
                height: 120
                property color ink: page.on ? "#000000" : "#ffffff"
                onInkChanged: requestPaint()
                onPaint: {
                    var c = getContext("2d");
                    c.reset();
                    c.strokeStyle = ink;
                    c.lineWidth = 12;
                    c.lineCap = "round";
                    c.beginPath();
                    c.arc(60, 64, 46, -Math.PI / 2 + 0.7, 3 * Math.PI / 2 - 0.7);
                    c.stroke();
                    c.beginPath();
                    c.moveTo(60, 8);
                    c.lineTo(60, 60);
                    c.stroke();
                }
            }
            MouseArea {
                id: tap
                anchors.fill: parent
                enabled: page.plug.online === true
                onClicked: {
                    page.wanted = !page.on;
                    giveUp.restart();
                    page.command("toggle");
                }
            }
        }
        QText {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 470
            font.pixelSize: 28
            opacity: 0.6
            text: !page.plug.online ? "Looking for the plug..." : page.on ? "On" : "Off"
        }
        // What the plug measures, when it reports it.
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 540
            spacing: 12
            visible: page.plug.online === true && page.plug.volts !== undefined && page.plug.volts !== null
            Repeater {
                model: [
                    { name: "Power", unit: "W", value: page.plug.watts, digits: page.plug.watts >= 100 ? 0 : 1 },
                    { name: "Voltage", unit: "V", value: page.plug.volts, digits: 0 },
                    { name: "Current", unit: "A", value: page.plug.amps, digits: 2 }
                ]
                delegate: Rectangle {
                    width: 212
                    height: 130
                    radius: 24
                    color: "#1a1a1a"
                    QText {
                        x: 22
                        y: 16
                        font.pixelSize: 22
                        opacity: 0.55
                        text: modelData.name
                    }
                    QNumber {
                        id: reading
                        x: 22
                        y: 52
                        font.pixelSize: 54
                        text: modelData.value === null || modelData.value === undefined ? "--" : Number(modelData.value).toFixed(modelData.digits)
                    }
                    QText {
                        anchors.right: parent.right
                        anchors.rightMargin: 22
                        anchors.baseline: reading.baseline
                        font.pixelSize: 24
                        opacity: 0.55
                        text: modelData.unit
                    }
                }
            }
        }
    }

    // Not paired: the code.
    Item {
        anchors.fill: parent
        visible: page.plug.paired !== true
        QText {
            x: 30
            y: 90
            font.pixelSize: 36
            font.weight: Font.Medium
            text: "Pair a plug"
        }
        QText {
            x: 30
            y: 138
            width: 660
            font.pixelSize: 22
            opacity: 0.55
            wrapMode: Text.WordWrap
            text: page.plug.pairing || page.plug.error || "Put the plug in pairing mode and type its 11-digit setup code"
            color: page.plug.error && !page.busy ? "#ff6b6b" : "#ffffff"
        }
        QNumber {
            x: 30
            y: 200
            font.pixelSize: 64
            text: {
                var c = page.code + "___________".slice(page.code.length);
                return c.slice(0, 4) + " " + c.slice(4, 7) + " " + c.slice(7);
            }
            opacity: page.code.length ? 1 : 0.35
        }
        Grid {
            x: 30
            y: 300
            columns: 4
            spacing: 12
            Repeater {
                model: ["1", "2", "3", "Del", "4", "5", "6", "0", "7", "8", "9", "Pair"]
                delegate: Rectangle {
                    readonly property bool action: modelData === "Pair"
                    readonly property bool ready: page.code.length === 11 && !page.busy
                    width: 156
                    height: 124
                    radius: 24
                    color: action ? (ready ? "#00d55b" : "#1d3a28") : "#262626"
                    scale: key.pressed ? 0.92 : 1
                    Behavior on scale { NumberAnimation { duration: 100 } }
                    Behavior on color { ColorAnimation { duration: 200 } }
                    QText {
                        anchors.centerIn: parent
                        font.pixelSize: action ? 34 : 46
                        color: action && !parent.ready ? "#668877" : "#ffffff"
                        text: modelData
                    }
                    MouseArea {
                        id: key
                        anchors.fill: parent
                        onClicked: {
                            if (page.busy)
                                return;
                            if (modelData === "Del")
                                page.code = page.code.slice(0, -1);
                            else if (modelData === "Pair") {
                                if (parent.ready)
                                    page.command("pair " + page.code);
                            } else if (page.code.length < 11)
                                page.code += modelData;
                        }
                    }
                }
            }
        }
    }
}
