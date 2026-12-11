import QtQml 2.14
import Qing.Snow 1.0

// The stock app's `global`: settings and device facts the screens read.
QtObject {
    property bool isInitialized: true
    property int language: Global.LANG_US
    property int product: Global.PROD_STANDARD
    property int serverType: Global.PRODUCTTION_SERVER
    property int standard: Global.STANDARD_EU
    property int temperatureUnit: Global.CelUnit
    property string temperatureUnitString: "°C"
    property int tvocUnit: Global.IndexUnit
    property string tvocUnitString: "index"
    property bool isShowAppView: false
    // The summary (clock, weather, readings) first: the view shows the page after its current one.
    property int currentMainPageIndex: 0
    property bool is24HModel: true
    property string currentSensorNameOfDataPage: "airCO2"
    property bool isDebugMode: false
    property bool isWiFiDebugMode: false
    property bool useHttp: false
    property string wifiMAC: ""
    property string miioMAC: ""
    property string miioDID: ""
    property string miioKEY: ""
    property var thirdMqttList: []
    property int thirdMqttState: Global.THIRD_DISABLED
    property string mqttStateString: ""
    property var mqttInfo: ({})
    property var offsetList: []
    property var aboutList: []
    // The power key is panel's, so these never fire; the stock QML connects to them.
    signal buttonLongPressed()
    signal buttonPressDown()
    signal buttonPressRelease()
    signal prepareForShutdown()
    signal triggerAlarm(var alarm, int triggeredTimes)
    signal triggerOverLimit(var scene)
    signal productUpdated()

    function is(what) { return false; }
    function getAirUnit(name) { return name === "Open a window" ? "ppm" : ""; }
    function getAirName(name) { return name; }
    function getDataPageSensors() { return ["airCO2", "airPM25", "airPM10", "airTVOC", "airNoise", "airTEMP", "airHUMI"]; }
    function setSensorValueOffset(name, value) {}
    function setSensorPercentageOffset(name, value) {}
    function getWiFiTestResult() { return ""; }
    function doReboot() {}
    function doShutdown() {}
    function doReset() {}
}
