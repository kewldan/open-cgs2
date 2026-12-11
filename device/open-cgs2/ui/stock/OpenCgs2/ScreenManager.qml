import QtQml 2.14
import Qing.Snow 1.0

// The stock screenManager. panel keeps the backlight (panel/src/screen.rs): the brightness and
// screen-off settings go to /userdata/open-cgs2/screen.json, which panel reads again when it
// changes.
QtObject {
    id: manager
    property bool isScreenOn: true
    property bool isAutoBrightness: true
    property int brightnessValue: 500
    property int screenSaver: Screen.FlipClockWithReadingsSaver
    property int screenSaverInterval: Screen.NeverInterval
    property int screenOffDischargeInterval: Screen.FiveMinutesInterval
    property int screenOffChargingInterval: Screen.NeverInterval
    property bool screenSaverDisplayReadings: true
    property var outLightInfo: ({})
    property int analogClockSaverDisplayType: 0
    function getAnalogClockSaverDisplayType() { return analogClockSaverDisplayType; }
    function setAnalogClockSaverDisplayType(t) { analogClockSaverDisplayType = t; }
    function requestScreenOn() {}
    function previewScreenSaver() {}
    signal openScreenSaver()
    signal closeScreenSaver()

    readonly property string file: "file:///userdata/open-cgs2/screen.json"
    // screen.json as read, so keys this page does not set are kept.
    property var prefs: ({})
    property bool loaded: false

    function minutes(interval) {
        switch (interval) {
        case Screen.OneMimuteInterval: return 1;
        case Screen.FiveMinutesInterval: return 5;
        case Screen.TenMinutesInterval: return 10;
        case Screen.FifteenMinutesInterval: return 15;
        case Screen.ThirtyMinutesInterval: return 30;
        default: return 0;
        }
    }
    function interval(minutes) {
        switch (minutes) {
        case 1: return Screen.OneMimuteInterval;
        case 5: return Screen.FiveMinutesInterval;
        case 10: return Screen.TenMinutesInterval;
        case 15: return Screen.FifteenMinutesInterval;
        case 30: return Screen.ThirtyMinutesInterval;
        default: return Screen.NeverInterval;
        }
    }

    function save() {
        if (!loaded)
            return;
        var p = Object.assign({}, prefs, {
            auto: isAutoBrightness,
            level: Math.max(20, Math.min(1000, Math.round(brightnessValue))),
            idle: minutes(screenOffDischargeInterval),
            idle_charging: minutes(screenOffChargingInterval)
        });
        if (JSON.stringify(p) === JSON.stringify(prefs))
            return;
        prefs = p;
        var x = new XMLHttpRequest();
        x.open("PUT", file);
        x.send(JSON.stringify(p));
    }

    // The slider sends a value for every step it moves; panel gets them at most 4 times a second.
    property Timer saving: Timer {
        interval: 250
        onTriggered: manager.save()
    }
    onIsAutoBrightnessChanged: saving.restart()
    onBrightnessValueChanged: saving.restart()
    onScreenOffDischargeIntervalChanged: saving.restart()
    onScreenOffChargingIntervalChanged: saving.restart()

    Component.onCompleted: {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            var p = {};
            try {
                p = JSON.parse(x.responseText) || {};
            } catch (e) {}
            prefs = p;
            isAutoBrightness = p.auto !== false;
            if (typeof p.level === "number")
                brightnessValue = Math.max(20, Math.min(1000, p.level));
            screenOffDischargeInterval = interval(p.idle === undefined ? 5 : p.idle);
            screenOffChargingInterval = interval(p.idle_charging || 0);
            loaded = true;
        };
        x.open("GET", file);
        x.send();
    }
}
