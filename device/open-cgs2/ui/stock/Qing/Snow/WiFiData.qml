import QtQml 2.14

// A network as the stock Wi-Fi pages show it, which the stock app's C++ made (OpenCgs2/WifiManager
// makes them now).
QtObject {
    property string ssid: ""
    property int rssiNum: 3
    property bool isEncrypted: true
    property bool isSaved: false
    property int state: WiFiState.UnconnectedState
}
