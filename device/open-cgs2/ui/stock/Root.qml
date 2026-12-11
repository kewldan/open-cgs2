import QtQuick 2.14
import QtQml.Models 2.14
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
    property QtObject wifiManager: stubs.wifiManager
    property QtObject updateController: stubs.updateController
    property RingtoneManager ringtoneManager: RingtoneManager {}
    property AlarmManager alarmManager: AlarmManager { ringtones: root.ringtoneManager }
    property QtObject developerController: stubs.developerController
    property QtObject overLimitManager: stubs.overLimitManager
    property QtObject batteryManager: stubs.batteryManager
    property QtObject buttonManager: stubs.buttonManager
    property QtObject qmlUtils: stubs.qmlUtils
    property ListModel hourlyModel: airdataController.hourlyModel
    // Prices for our Crypto and Rates pages, added to the stock pages by extract-stock-ui.py.
    property Market market: Market {}

    Ventilation {
        sensor: root.airdataController.airCO2
        ringtones: root.ringtoneManager
    }

    Fireworks {
        parent: root.overlay
        anchors.fill: parent
        z: 900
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
