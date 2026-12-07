import QtQml 2.14

// The stock app's WiFiState values, which its QML compares against.
QtObject {
    enum Values {
        UnusableState,
        UnconnectedState,
        ConnectingState,
        ObtainingIpState,
        ConnectedState
    }
}
