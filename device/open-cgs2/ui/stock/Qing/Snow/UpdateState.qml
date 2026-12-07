import QtQml 2.14

// The stock app's UpdateState values, which its QML compares against.
QtObject {
    enum Values {
        CheckingState,
        CheckedState,
        DownloadingState,
        InstallingState
    }
}
