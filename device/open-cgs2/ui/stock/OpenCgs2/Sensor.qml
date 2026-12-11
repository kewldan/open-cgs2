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
    // The About pages colour each level's bar from these and pick out the current one by comparing
    // its colour with evalutionColor using ===, so each is a color value equal to the one a string
    // gives (a string never equals a color, and Qt.lighter's trip through HSV shifts some).
    readonly property var evalutionDataList: levelNames.map(function(n, i) {
        return { description: n, color: exactColor(levelColors[Math.min(i, levelColors.length - 1)]) };
    })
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
    function exactColor(hex) {
        var n = parseInt(hex.slice(1), 16);
        return Qt.rgba((n >> 16 & 255) / 255, (n >> 8 & 255) / 255, (n & 255) / 255, 1);
    }
    function format(v) { return Number(v).toFixed(decimals); }
}
