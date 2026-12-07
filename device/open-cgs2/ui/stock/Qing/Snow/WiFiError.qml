import QtQml 2.14

// The stock app's WiFiError values, which its QML compares against.
QtObject {
    enum Values {
        NewNetworkError,
        PasswordIncorrectError,
        RemoveNetworkError,
        TimeoutError
    }
}
