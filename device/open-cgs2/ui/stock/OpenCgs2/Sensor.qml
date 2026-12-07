import QtQml 2.14
import Qing.Snow 1.0

// One reading as the stock app's C++ gave it to the QML: the value as text, its unit, its state and
// the colour of its level, with the level names and bounds for the About pages.
QtObject {
    property string name
    property int airType: -1
    property string unitString
    property var rawValue: null
    property int decimals: 0
    // Upper bounds of each level but the last, and the levels' names and colours.
    property var bounds: []
    property var levelNames: []
    property var levelColors: ["#00d55b", "#ffc22d", "#ff8f2d", "#ff4b4b", "#b44bff"]
    property string remainingTimeString
    property int initializingProcess: 0
    property bool initializing: false

    readonly property bool valid: rawValue !== null && rawValue !== undefined && !isNaN(rawValue)
    // No reading (the PM sensor sleeps at night) is "--", not the "0" the stock cards show while
    // a sensor prepares.
    readonly property int state: initializing ? AirState.InitializingState : AirState.CollectingState
    readonly property string valueString: valid ? Number(rawValue).toFixed(decimals) : "--"
    readonly property int level: valid ? levelOf(rawValue) : -1
    readonly property color evalutionColor: colorFor(rawValue)
    readonly property color color: evalutionColor
    readonly property var evalutionValueList: bounds
    readonly property var evalutionDataList: levelNames
    readonly property string evalutionDescription: level < 0 || level >= levelNames.length ? "" : levelNames[level]
    readonly property var realRawValue: rawValue
    readonly property var realRawValue2: null

    function levelOf(v) {
        for (var i = 0; i < bounds.length; i++)
            if (v <= bounds[i])
                return i;
        return bounds.length;
    }
    function colorFor(v) {
        if (v === null || v === undefined || isNaN(v) || bounds.length === 0)
            return "#ffffff";
        return levelColors[levelOf(v)];
    }
    function format(v) { return Number(v).toFixed(decimals); }
}
