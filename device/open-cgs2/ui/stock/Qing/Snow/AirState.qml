import QtQml 2.14

// The stock app's AirState values, which its QML compares against.
QtObject {
    enum Values {
        InitializingState,
        PreparingState,
        CollectingState,
        AbnormalState
    }
}
