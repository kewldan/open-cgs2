import QtQuick 2.14
import QtQuick.Window 2.14
import QtQml.Models 2.14
import "kit"
import "screens"

// The demo of the kit: four pages side by side, swiped through. On a device the readings are
// sensord's; anywhere else, made-up ones that drift.
Window {
    id: root
    visible: true
    width: 720
    height: 720
    color: Theme.background

    readonly property string sensorsUrl: "file:///run/open-cgs2/sensors"
    property bool live: false
    property var air: ({ co2: 612, temperature: 22.4, humidity: 41, tvoc: 58, pm25: 6, pm10: 9, battery: 82, charging: true })
    // About a reading every 10 minutes, oldest first, by key.
    property var history: makeHistory()
    property date now: new Date()

    function makeHistory() {
        var out = {}, base = { co2: 650, temperature: 22, humidity: 42, pm25: 7 }, amp = { co2: 250, temperature: 1.5, humidity: 6, pm25: 5 };
        for (var key in base) {
            var a = [];
            for (var i = 0; i < 144; i++)
                a.push(base[key] + amp[key] * (Math.sin(i / 11 + key.length) + 0.4 * Math.sin(i / 3.7)) / 1.4);
            out[key] = a;
        }
        return out;
    }

    function readSensors() {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            try {
                air = JSON.parse(x.responseText);
                live = true;
            } catch (e) {
                live = false;
            }
        };
        x.open("GET", sensorsUrl);
        x.send();
    }

    // The performance overlay starts shown when /userdata/open-cgs2/perf has anything in it; a tap
    // on the time switches it.
    function readPerfFlag() {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState === XMLHttpRequest.DONE && x.responseText.trim() !== "")
                perf.shown = true;
        };
        x.open("GET", "file:///userdata/open-cgs2/perf");
        x.send();
    }

    function drift() {
        var a = air;
        a.co2 = Math.round(Math.max(420, Math.min(1800, a.co2 + (Math.random() - 0.45) * 30)));
        a.temperature = Math.round((a.temperature + (Math.random() - 0.5) * 0.2) * 10) / 10;
        air = a;
    }

    Component.onCompleted: readPerfFlag()

    Timer {
        interval: 2000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            now = new Date();
            readSensors();
            if (!live)
                drift();
        }
    }

    // Draws every digit once in each numeral size at start, almost transparent, so that their
    // glyphs are made before they first appear in a swipe (up to 20 ms each on the device).
    Column {
        opacity: 0.01
        Repeater {
            model: [Theme.roles.display[0], Theme.roles.number[0], 56, 44]
            Text { font.family: Theme.numbers; font.pixelSize: modelData; text: "0123456789.–%" }
        }
    }

    StatusBar {
        id: status
        width: parent.width
        now: root.now
        battery: air.battery
        charging: air.charging === true
        MouseArea {
            width: 160
            height: parent.height
            onClicked: perf.shown = !perf.shown
        }
    }
    ListView {
        id: pages
        anchors.top: status.bottom
        anchors.bottom: dots.top
        anchors.bottomMargin: 12
        width: parent.width
        orientation: ListView.Horizontal
        snapMode: ListView.SnapOneItem
        highlightRangeMode: ListView.StrictlyEnforceRange
        boundsBehavior: Flickable.StopAtBounds
        highlightMoveDuration: 250
        interactive: !dialog.visible
        clip: true
        model: ObjectModel {
            HomeScreen { width: pages.width; height: pages.height; air: root.air }
            AirScreen { width: pages.width; height: pages.height; air: root.air; history: root.history }
            DisplayScreen { width: pages.width; height: pages.height; onRestart: dialog.open() }
            GalleryScreen { width: pages.width; height: pages.height }
        }
    }
    PageDots {
        id: dots
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 20
        count: pages.count
        current: pages.currentIndex
    }
    PerfOverlay {
        id: perf
        x: Theme.margin
        anchors.bottom: dots.top
        anchors.bottomMargin: 12
        z: 10
    }
    Dialog {
        id: dialog
        title: "Restart the device?"
        text: "The screen goes dark for about a minute while it starts again."
        acceptText: "Restart"
        acceptKind: "danger"
    }
}
