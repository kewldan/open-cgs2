import QtQml 2.14
import Qing.Snow 1.0

// The stock screenManager. panel keeps the backlight (panel/src/screen.rs): the brightness and
// screen-off settings, the night's (datetimeManager.nightTimer) with them, go to
// /userdata/open-cgs2/screen.json, which panel reads again when it changes.
QtObject {
    id: manager
    // As panel has it (Link.qml): what only the eye needs rests while the screen is dark.
    readonly property bool isScreenOn: link.screenOn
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

    function parse(time, other) {
        var m = /^(\d+):(\d+)$/.exec(time || "");
        return m ? Number(m[1]) * 60 + Number(m[2]) : other;
    }

    function save() {
        var night = datetimeManager.nightTimer;
        prefs.put({
            auto: isAutoBrightness,
            level: Math.max(20, Math.min(1000, Math.round(brightnessValue))),
            idle: minutes(screenOffDischargeInterval),
            idle_charging: minutes(screenOffChargingInterval),
            night: { on: night.enabled, from: night.startMinutesString, to: night.endMinutesString }
        });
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
    // Not a Connections, which has an `enabled` of its own.
    Component.onCompleted: {
        var night = datetimeManager.nightTimer;
        night.enabledChanged.connect(saving.restart);
        night.startMinutesChanged.connect(saving.restart);
        night.endMinutesChanged.connect(saving.restart);
    }

    property Doc prefs: Doc {
        name: "screen"
        onReady: {
            var p = value, n = p.night || {}, night = datetimeManager.nightTimer;
            manager.isAutoBrightness = p.auto !== false;
            if (typeof p.level === "number")
                manager.brightnessValue = Math.max(20, Math.min(1000, p.level));
            manager.screenOffDischargeInterval = manager.interval(p.idle === undefined ? 5 : p.idle);
            manager.screenOffChargingInterval = manager.interval(p.idle_charging || 0);
            night.enabled = n.on === true;
            night.startMinutes = manager.parse(n.from, 0);
            night.endMinutes = manager.parse(n.to, 480);
        }
    }
}
