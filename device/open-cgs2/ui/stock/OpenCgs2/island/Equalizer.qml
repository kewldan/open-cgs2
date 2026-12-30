import QtQuick 2.14

// Four green bars that dance to the island's `beat` while the music plays and lie low while it is
// paused (-1).
Row {
    id: bars
    property int beat: -1
    property color ink: "#1ed760"
    spacing: 4
    height: 26
    Repeater {
        model: 4
        Rectangle {
            anchors.bottom: parent.bottom
            width: 5
            radius: 2.5
            color: bars.ink
            // Two waves of their own for each bar, 5 to 26 px together.
            height: bars.beat < 0 ? 5 : 15.5 + 6.5 * Math.sin(bars.beat * (0.62 + index * 0.09) + index * 1.9)
                                             + 4 * Math.sin(bars.beat * (0.29 + index * 0.05) + index * 0.7)
        }
    }
}
