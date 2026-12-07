import QtQml 2.14

// The stock app's Screen values, which its QML compares against.
QtObject {
    enum Values {
        OneMimuteInterval,
        FiveMinutesInterval,
        TenMinutesInterval,
        FifteenMinutesInterval,
        ThirtyMinutesInterval,
        NeverInterval,
        FlipClockSaver,
        FlipClockWithReadingsSaver,
        AnalogClockCustomSaver
    }
}
