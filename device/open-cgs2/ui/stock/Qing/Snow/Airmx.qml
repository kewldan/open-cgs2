import QtQml 2.14

// The stock app's Airmx values, which its QML compares against.
QtObject {
    enum Values {
        UnconnectedState,
        ConnectingState,
        VerifyingState,
        PreparingState,
        PreparedState,
        ConnectedState,
        AbnormalState,
        SmartMode,
        SilentMode,
        FrenzyMode
    }
}
