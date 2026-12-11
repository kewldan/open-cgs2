import QtQml 2.14
import Qing.Snow 1.0

// The rest of the stock app's objects, with nothing behind them yet.
QtObject {
    property QtObject appController: QtObject {
        property QtObject airmxApp: QtObject {
            property int mode: Airmx.SmartMode
            property int state: Airmx.UnconnectedState
            property bool isPaired: false
            property bool isPowerOn: false
            property bool isDeviceOnline: false
            property bool isHeaterOn: false
            property int cadr: 0
            property int silentTimer: 0
            property int powerOnTimer: 0
            property int heaterOnTimer: 0
            property string png: ""
            function removePair() {}
        }
        property var otherApp: ({})
        property var miioApp: ({})
        property var haierApp: ({})
        property var jingdongApp: ({})
        property var thirdAppList: []
        function syncRealTimeData() {}
        function requestMqttInfo() {}
    }
    property QtObject wifiManager: QtObject {
        property int state: WiFiState.ConnectedState
        property bool wlanEnabled: true
        property var wifiList: []
        property var wifiConnection: ({ ssid: "", rssi: -50 })
        property int rssiNum: 3
        function refreshWiFi() {}
        function reconnectNetwork() {}
        function reconnectNetworkWithCache() {}
        function getWiFiDataList() { return []; }
        function connectWithPasswd(a, b) {}
        function connectWithNetId(a) {}
        function connectWithKeymgmt(a, b, c) {}
        function forgetNetwork(a) {}
    }
    property QtObject developerController: QtObject {
        property bool testMode: false
        property bool isAdbdServiceEnabled: true
        function playAudio() {}
        function uploadAllLogs() {}
        function startEggs() {}
        function restoreTemperatureCompensation() {}
        function recordAudio() {}
        function enterTestMode() {}
        function clearUselessFiles() {}
    }
    // The alert's page ("Open a window" is ours) tells it to stop the sound.
    property QtObject overLimitManager: QtObject {
        function stopPlay() {}
    }
    property QtObject batteryManager: QtObject {
        property bool isShowBatteryPrecentage: true
        property bool isCharging: false
        property int capacity: 100
        property int voltage: 0
        property int current: 0
    }
    property QtObject buttonManager: QtObject {
        signal pressButton()
        signal releaseButton()
    }
    property QtObject qmlUtils: QtObject {
        function isErrorData(v) { return v === undefined || v === null || v === "" || v === "--" || isNaN(Number(v)); }
        function valueValid(v) { return !isErrorData(v); }
        function getHourFromMinutes(m) { return Math.floor(m / 60); }
        function getMinuteFromMinutes(m) { return m % 60; }
        function getAirRange(type) { return [0, 100]; }
    }
}
