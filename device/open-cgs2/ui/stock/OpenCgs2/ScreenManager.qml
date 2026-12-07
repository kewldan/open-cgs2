import QtQml 2.14
import Qing.Snow 1.0

// The stock screenManager. panel keeps the backlight, so these are what the screens show.
QtObject {
    property bool isScreenOn: true
    property bool isAutoBrightness: true
    property int brightnessValue: 50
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
}
