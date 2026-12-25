import QtQuick 2.14
import Qing.Snow 1.0

// The stock app's wifiManager for its Wi-Fi pages and the status bar, on panel's Wi-Fi
// (panel/src/wifi.rs): commands go to /run/open-cgs2/wifi-cmd, the state comes from
// /run/open-cgs2/wifi.json, read every 2 s while the Wi-Fi pages ask for networks and every 10 s
// otherwise.
Item {
    id: manager
    visible: false

    property int state: WiFiState.UnconnectedState
    property bool wlanEnabled: true
    property var wifiList: []
    property WiFiData wifiConnection: WiFiData {}
    readonly property int rssiNum: wifiConnection.rssiNum
    property var last: null
    property bool watching: false
    property int seenEvent: 0

    signal wifiListWillChange()
    signal forgetNetworkFinished()
    signal errorOccured(int error, string ssid)

    function strength(rssi) {
        return rssi === null || rssi === undefined ? 3 : rssi >= -55 ? 4 : rssi >= -65 ? 3 : rssi >= -75 ? 2 : 1;
    }

    function send(cmd) {
        var x = new XMLHttpRequest();
        x.open("PUT", "file:///run/open-cgs2/wifi-cmd");
        x.send(JSON.stringify(cmd));
        watching = true;
        stopWatching.restart();
        later.restart();
    }

    function refreshWiFi() { send({ op: "scan" }); }
    function getWiFiDataList() { return wifiList; }
    function connectWithPasswd(ssid, passwd) { send({ op: "connect", ssid: ssid, psk: passwd, key: passwd ? "WPA2" : "NONE" }); }
    function connectWithKeymgmt(ssid, passwd, keymgmt) { send({ op: "connect", ssid: ssid, psk: passwd, key: keymgmt }); }
    function connectWithNetId(ssid) { send({ op: "select", ssid: ssid }); }
    function reconnectNetwork(ssid) { send({ op: "select", ssid: ssid }); }
    function reconnectNetworkWithCache() {}
    function forgetNetwork(ssid) { send({ op: "forget", ssid: ssid }); }

    onWlanEnabledChanged: if (last && last.enabled !== wlanEnabled) send({ op: "enable", on: wlanEnabled })

    Component {
        id: dataOf
        WiFiData {}
    }

    function apply(v) {
        var busy = v.busy || "";
        var st = !v.enabled ? WiFiState.UnconnectedState
            : busy ? WiFiState.ConnectingState
            : v.state === "COMPLETED" && v.ip ? WiFiState.ConnectedState
            : v.state === "COMPLETED" ? WiFiState.ObtainingIpState
            : ["ASSOCIATING", "ASSOCIATED", "AUTHENTICATING", "4WAY_HANDSHAKE", "GROUP_HANDSHAKE"].indexOf(v.state) >= 0 ? WiFiState.ConnectingState
            : v.state === "INTERFACE_DISABLED" ? WiFiState.UnusableState
            : WiFiState.UnconnectedState;
        state = st;
        wifiConnection.ssid = busy || v.ssid;
        wifiConnection.rssiNum = strength(v.rssi);
        wifiConnection.isEncrypted = v.secure !== false;
        wifiConnection.isSaved = true;
        wifiConnection.state = st;

        // The list: networks other than the one we are on or joining, made again only when it changes.
        var shown = (v.networks || []).filter(function(n) {
            return n.ssid !== wifiConnection.ssid || st === WiFiState.UnconnectedState;
        });
        var key = JSON.stringify(shown.map(function(n) { return [n.ssid, strength(n.rssi), n.secure, n.saved]; }));
        if (key !== listKey) {
            listKey = key;
            wifiListWillChange();
            var old = wifiList;
            wifiList = shown.map(function(n) {
                return dataOf.createObject(manager, { ssid: n.ssid, rssiNum: strength(n.rssi), isEncrypted: n.secure, isSaved: n.saved });
            });
            old.forEach(function(o) { o.destroy(); });
        }

        if (v.event && v.event.n > seenEvent) {
            var first = seenEvent === 0 && last === null;
            seenEvent = v.event.n;
            if (!first) {
                var k = v.event.kind;
                if (k === "forgot")
                    forgetNetworkFinished();
                else
                    errorOccured(k === "password" ? WiFiError.PasswordIncorrectError
                                 : k === "timeout" ? WiFiError.TimeoutError
                                 : k === "forget-failed" ? WiFiError.RemoveNetworkError
                                 : WiFiError.NewNetworkError, v.event.ssid);
            }
        }
        last = v;
    }
    property string listKey: ""

    function read() {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            try {
                manager.apply(JSON.parse(x.responseText));
            } catch (e) {}
        };
        x.open("GET", "file:///run/open-cgs2/wifi.json");
        x.send();
    }

    Timer {
        id: stopWatching
        interval: 120000
        onTriggered: manager.watching = false
    }
    Timer {
        id: later
        interval: 700
        onTriggered: manager.read()
    }
    Timer {
        interval: manager.watching ? 2000 : 10000
        running: screenManager.isScreenOn
        repeat: true
        triggeredOnStart: true
        onTriggered: if (!uiPrefs.swiping) manager.read()
    }
}
