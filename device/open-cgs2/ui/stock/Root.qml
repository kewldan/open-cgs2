import QtQuick 2.14
import QtQml.Models 2.14
import Qing.Controls 1.0
import "OpenCgs2"

// The stock screen (StockMain.qml, the stock main.qml) with what the stock app's C++ gave its QML:
// objects declared here are found by name from every stock file below, as the context properties
// were.
StockMain {
    id: root
    property bool isDesktop: false
    property bool isHydra: false

    // The settings the control panel shares (panel/src/link): each is read again once it says so.
    property Link link: Link {
        onChanged: {
            switch (name) {
            case "screen": screenManager.prefs.load(); break;
            case "sound": ringtoneManager.prefs.load(); break;
            case "ventilation": ventilation.prefs.load(); break;
            case "ui": uiPrefs.doc.load(); break;
            case "market":
            case "portfolio": market.load(); break;
            case "location": locationController.loadLocation(); break;
            case "spotify": spotify.load(); break;
            case "system": systemPrefs.load(); break;
            }
        }
        onCommand: {
            switch (cmd.op) {
            case "test_sound":
                // Not over an alarm, which `stop_sound` does not stop either.
                if (cmd.kind === "voice")
                    voice.sample();
                else if (alarmManager.ringing === 0)
                    ringtoneManager.test(cmd.kind, cmd.ringtone);
                break;
            case "stop_sound":
                if (alarmManager.ringing === 0)
                    ringtoneManager.stopPlay();
                break;
            case "fireworks": fireworks.play(cmd.on); break;
            case "message": message.show(cmd.text, cmd.seconds); break;
            }
        }
    }
    property UiPrefs uiPrefs: UiPrefs {
        onClock24Changed: global.is24HModel = clock24
        onBatteryPercentageChanged: batteryManager.isShowBatteryPrecentage = batteryPercentage
    }
    property Doc systemPrefs: Doc {
        name: "system"
        onReady: root.loadPerf()
    }
    property StockGlobal global: StockGlobal {
        onIs24HModelChanged: uiPrefs.clock24 = is24HModel
    }
    property AirDataController airdataController: AirDataController {}
    property DatetimeManager datetimeManager: DatetimeManager { clock24: global.is24HModel }
    property LocationController locationController: LocationController {}
    property ScreenManager screenManager: ScreenManager {}
    property Stubs stubs: Stubs {}
    property WifiManager wifiManager: WifiManager {}
    property RingtoneManager ringtoneManager: RingtoneManager {}
    property AlarmManager alarmManager: AlarmManager { ringtones: root.ringtoneManager }
    property QtObject developerController: stubs.developerController
    property QtObject overLimitManager: stubs.overLimitManager
    // The battery, from sensord's readings; whether the status bar shows its number is kept.
    property QtObject batteryManager: QtObject {
        property bool isShowBatteryPrecentage: true
        onIsShowBatteryPrecentageChanged: uiPrefs.batteryPercentage = isShowBatteryPrecentage
        readonly property bool isCharging: root.airdataController.charging
        readonly property int capacity: Math.max(0, root.airdataController.battery)
        property int voltage: 0
        property int current: 0
    }
    property QtObject buttonManager: stubs.buttonManager
    property QtObject qmlUtils: stubs.qmlUtils
    property ListModel hourlyModel: airdataController.hourlyModel
    // Prices for our Crypto and Rates pages, added to the stock pages by stockui.
    property Market market: Market {}
    // What Spotify plays, for its page and the island.
    property Spotify spotify: Spotify {}
    // What is said to the island, and what comes of it.
    property Voice voice: Voice {}
    property Speech speech: Speech {
        onBegan: voice.spoken(seconds)
    }
    // The island at the top of the main pages; the stock stacks tell it their depth (stockui).
    property Island island: Island {
        parent: root.overlay
        z: 950
    }

    property Ventilation ventilation: Ventilation {
        sensor: root.airdataController.airCO2
        ringtones: root.ringtoneManager
    }

    Fireworks {
        id: fireworks
        parent: root.overlay
        anchors.fill: parent
        z: 900
        newYear: systemPrefs.value.new_year !== false
    }

    // Black on the black of the screen's corner: see `pace` in UiPrefs.qml.
    Rectangle {
        parent: root.overlay
        x: uiPrefs.pace
        width: 1
        height: 1
        color: "#000000"
        visible: uiPrefs.swiping
    }

    Message {
        id: message
        parent: root.overlay
        anchors.fill: parent
        z: 970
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
    // anything in it; the control panel writes it before system.json.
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
    function loadPerf() {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState === XMLHttpRequest.DONE)
                perf.active = x.responseText.trim() !== "";
        };
        x.open("GET", "file:///userdata/open-cgs2/perf");
        x.send();
    }
}
