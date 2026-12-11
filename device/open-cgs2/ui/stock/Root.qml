import QtQuick 2.14
import QtQml.Models 2.14
import Qt.labs.settings 1.0
import Qing.Controls 1.0
import "OpenCgs2"

// The stock screen (StockMain.qml, the stock main.qml) with what the stock app's C++ gave its QML:
// objects declared here are found by name from every stock file below, as the context properties
// were.
StockMain {
    id: root
    property bool isDesktop: false
    property bool isHydra: false

    property StockGlobal global: StockGlobal {}
    property AirDataController airdataController: AirDataController {}
    property DatetimeManager datetimeManager: DatetimeManager {}
    property LocationController locationController: LocationController {}
    property ScreenManager screenManager: ScreenManager {}
    property Stubs stubs: Stubs {}
    property QtObject appController: stubs.appController
    property WifiManager wifiManager: WifiManager {}
    property RingtoneManager ringtoneManager: RingtoneManager {}
    property AlarmManager alarmManager: AlarmManager { ringtones: root.ringtoneManager }
    property QtObject developerController: stubs.developerController
    property QtObject overLimitManager: stubs.overLimitManager
    // The battery, from sensord's readings; whether the status bar shows its number is kept.
    property QtObject batteryManager: QtObject {
        id: battery
        property bool isShowBatteryPrecentage: true
        readonly property bool isCharging: root.airdataController.charging
        readonly property int capacity: Math.max(0, root.airdataController.battery)
        property int voltage: 0
        property int current: 0
    }
    Settings {
        fileName: "/userdata/open-cgs2/screen-prefs.ini"
        property alias batteryPercentage: battery.isShowBatteryPrecentage
    }
    property QtObject buttonManager: stubs.buttonManager
    property QtObject qmlUtils: stubs.qmlUtils
    property ListModel hourlyModel: airdataController.hourlyModel
    // Prices for our Crypto and Rates pages, added to the stock pages by stockui.
    property Market market: Market {}
    // What Spotify plays, for its page and the island.
    property Spotify spotify: Spotify {}
    // The island at the top of the main pages; the stock stacks tell it their depth (stockui).
    property Island island: Island {
        parent: root.overlay
        z: 950
    }

    Ventilation {
        sensor: root.airdataController.airCO2
        ringtones: root.ringtoneManager
    }

    Fireworks {
        parent: root.overlay
        anchors.fill: parent
        z: 900
    }

    // The characters the pages show, drawn once above the screen in each font and weight they use
    // and then hidden. Qt sends a glyph to the GPU when it is first drawn, a frame or more of the
    // render thread's time for a handful of them, and that would otherwise fall into a swipe or a
    // tick of the clock.
    Column {
        id: glyphs
        readonly property string ascii: {
            var s = "";
            for (var c = 32; c < 127; c++)
                s += String.fromCharCode(c);
            return s;
        }
        readonly property string letters: {
            var s = ascii + "°·…–—’“”€₽³μ×•Ёё";
            for (var c = 0x410; c < 0x450; c++)
                s += String.fromCharCode(c);
            return s;
        }
        anchors.bottom: parent.top
        Repeater {
            model: [Font.Normal, Font.Light, Font.Medium]
            QText {
                textFormat: Text.PlainText
                font.weight: modelData
                text: glyphs.letters
            }
        }
        QNumber {
            textFormat: Text.PlainText
            text: glyphs.ascii + "°€₽"
        }
        Timer {
            interval: 5000
            running: true
            onTriggered: glyphs.visible = false
        }
    }

    // Our frame-rate overlay (ui/qml/kit) over the stock screen while /userdata/open-cgs2/perf has
    // anything in it.
    Loader {
        id: perf
        parent: root.overlay
        x: 24
        y: 580
        z: 1000
        active: false
        source: "../qml/kit/PerfOverlay.qml"
        onLoaded: item.shown = true
    }
    Component.onCompleted: {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState === XMLHttpRequest.DONE && x.responseText.trim() !== "")
                perf.active = true;
        };
        x.open("GET", "file:///userdata/open-cgs2/perf");
        x.send();
    }
}
