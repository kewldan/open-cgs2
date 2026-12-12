import QtQuick 2.14
import Qing.Controls 1.0
import Qing.Frames 1.0

// Settings → Phone: the link to the alarms' page (panel/src/web.rs) as a QR code.
QPage {
    id: control
    title: "Phone"
    property var info: ({ url: "", qr: [] })

    Timer {
        interval: 3000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            var x = new XMLHttpRequest();
            x.onreadystatechange = function() {
                if (x.readyState !== XMLHttpRequest.DONE)
                    return;
                try {
                    var v = JSON.parse(x.responseText);
                    if (JSON.stringify(v) !== JSON.stringify(control.info))
                        control.info = v;
                } catch (e) {}
            };
            x.open("GET", "file:///run/open-cgs2/web.json");
            x.send();
        }
    }

    initialItem: QChildPage {
        title: control.title
        onExited: control.exited()

        Column {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 24
            visible: control.info.qr.length > 0
            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 400
                height: 400
                radius: 24
                color: "#ffffff"
                Canvas {
                    anchors.centerIn: parent
                    readonly property var rows: control.info.qr
                    // Whole pixels a module, with the quiet zone of four around.
                    readonly property int module: rows.length > 0 ? Math.floor(400 / (rows.length + 8)) : 1
                    width: rows.length * module
                    height: width
                    onRowsChanged: requestPaint()
                    onPaint: {
                        var c = getContext("2d");
                        c.clearRect(0, 0, width, height);
                        c.fillStyle = "#000000";
                        for (var y = 0; y < rows.length; y++)
                            for (var i = 0; i < rows.length; i++)
                                if (rows[y][i] === "1")
                                    c.fillRect(i * module, y * module, module, module);
                    }
                }
            }
            QText {
                width: 640
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                font.pixelSize: 28
                text: "Scan to set alarms from a phone\non the same Wi-Fi"
            }
        }
        QText {
            anchors.centerIn: parent
            visible: control.info.qr.length === 0
            text: "Connect to Wi-Fi first"
        }
    }
}
