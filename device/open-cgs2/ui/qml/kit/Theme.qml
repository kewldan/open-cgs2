pragma Singleton
import QtQuick 2.14

// The look every kit item takes: colours, type, spacing and the air-quality levels. Sized for the
// CGS2's 720×720 screen seen from arm's length.
QtObject {
    // Surfaces, from the back to the front.
    readonly property color background: "#0b0d12"
    readonly property color surface: "#151922"
    readonly property color surfaceHigh: "#1e2430"
    readonly property color outline: "#2a3140"
    readonly property color text: "#f2f4f8"
    readonly property color muted: "#8a93a6"
    readonly property color faint: "#4a5263"
    readonly property color accent: "#5b8cff"
    readonly property color accentSoft: "#22305a"
    readonly property color textOnAccent: "#ffffff"
    readonly property color danger: "#eb5757"

    // Good, Fair, Poor and Bad.
    readonly property var levelNames: ["Good", "Fair", "Poor", "Bad"]
    readonly property var levelColors: ["#4cd07d", "#f2c94c", "#f2994a", "#eb5757"]
    // Upper bounds of Good, Fair and Poor for each reading.
    readonly property var limits: ({ co2: [800, 1000, 1500], tvoc: [66, 92, 137], pm25: [9, 35.4, 55.4], pm10: [54, 154, 254] })

    // 0 Good to 3 Bad, or -1 for a reading without levels or without a value.
    function level(key, value) {
        var l = limits[key];
        if (!l || value === undefined || value === null)
            return -1;
        for (var i = 0; i < l.length; i++)
            if (value <= l[i])
                return i;
        return l.length;
    }
    function levelColor(key, value) {
        var l = level(key, value);
        return l < 0 ? muted : levelColors[l];
    }

    readonly property int unit: 8
    readonly property int gap: 16
    readonly property int margin: 32
    readonly property int radius: 28
    readonly property int radiusSmall: 16
    readonly property int touch: 72
    readonly property int animation: 160

    // The device's fonts; elsewhere (the emulator) the same families when they are installed.
    readonly property FontLoader dinLoader: FontLoader { source: "file:///usr/share/fonts/DIN_Condensed_QP.ttf" }
    readonly property FontLoader regularLoader: FontLoader { source: "file:///usr/share/fonts/Roboto-Regular.ttf" }
    readonly property FontLoader mediumLoader: FontLoader { source: "file:///usr/share/fonts/Roboto-Medium.ttf" }
    readonly property string numbers: dinLoader.status === FontLoader.Ready ? dinLoader.name : "DIN Condensed"
    readonly property string family: regularLoader.status === FontLoader.Ready ? regularLoader.name : "Roboto"
    readonly property string familyMedium: mediumLoader.status === FontLoader.Ready ? mediumLoader.name : "Roboto Medium"

    // The type scale: pixel size, medium weight, numeral font.
    readonly property var roles: ({
        display: [168, false, true],
        number: [72, false, true],
        headline: [40, true, false],
        title: [30, true, false],
        body: [26, false, false],
        label: [22, true, false],
        caption: [20, false, false]
    })
}
