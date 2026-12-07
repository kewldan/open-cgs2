import QtQml 2.14

// The stock app's LocationError values, which its QML compares against.
QtObject {
    enum Values {
        NotSupportYetError,
        GetWeatherForecastError,
        GetAQIForecastError
    }
}
