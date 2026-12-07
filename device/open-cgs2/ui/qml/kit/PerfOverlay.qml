import QtQuick 2.14
import QtQuick.Window 2.14

// The frame rate of the window it is in while something moves, with the longest frame and the
// frames over 20 ms of each second, and the last 30 seconds as bars (grey: nothing moved). While
// shown it also logs a line a second ("perf fps=… moving=… worst=…ms slow=…") to qmlscene's
// stderr, the device's screen.log.
//
// Qt draws nothing while nothing changes, so only frames that follow another within 50 ms count
// as moving, and a gap over 120 ms is taken for a pause rather than a slow frame. Frame times are
// taken on the GUI thread when frameSwapped arrives from the render thread, so they jitter by a
// few milliseconds.
Rectangle {
    id: overlay
    property bool shown: false
    // Frames drawn in the last second, and the rate while moving (-1: nothing moved).
    property int fps: 0
    property int moving: -1
    property int worst: 0
    property int slow: 0
    // The last 30 seconds' moving rates, oldest first.
    property var history: new Array(30).fill(-1)

    property double lastSwap: 0
    property double lastGap: 1000
    property int frames: 0
    property int movingFrames: 0
    property double movingMs: 0
    property int worstNow: 0
    property int slowNow: 0

    function tone(rate) {
        return rate < 0 ? "#4a5263" : rate >= 50 ? "#4cd07d" : rate >= 30 ? "#f2c94c" : "#eb5757";
    }

    visible: shown
    width: 300
    height: 112
    radius: Theme.radiusSmall
    color: "#e0000000"

    Connections {
        target: overlay.shown ? overlay.Window.window : null
        onFrameSwapped: {
            var t = Date.now();
            var dt = t - overlay.lastSwap;
            var following = overlay.lastGap < 50 && dt < 120;
            overlay.lastSwap = t;
            overlay.lastGap = dt;
            overlay.frames++;
            if (following) {
                overlay.movingFrames++;
                overlay.movingMs += dt;
                overlay.worstNow = Math.max(overlay.worstNow, dt);
                if (dt > 20)
                    overlay.slowNow++;
            }
        }
    }
    Timer {
        interval: 1000
        running: overlay.shown
        repeat: true
        onTriggered: {
            overlay.fps = overlay.frames;
            overlay.moving = overlay.movingMs > 0 ? Math.round(1000 * overlay.movingFrames / overlay.movingMs) : -1;
            overlay.worst = overlay.worstNow;
            overlay.slow = overlay.slowNow;
            var h = overlay.history.slice(1);
            h.push(overlay.moving);
            overlay.history = h;
            console.log("perf fps=" + overlay.fps + " moving=" + overlay.moving + " worst=" + overlay.worst + "ms slow=" + overlay.slow);
            overlay.frames = 0;
            overlay.movingFrames = 0;
            overlay.movingMs = 0;
            overlay.worstNow = 0;
            overlay.slowNow = 0;
        }
    }

    Text {
        x: 14
        y: 8
        color: overlay.tone(overlay.moving)
        font.family: Theme.family
        font.pixelSize: 20
        text: (overlay.moving < 0 ? "idle" : overlay.moving + " fps") + "   worst " + overlay.worst + " ms   slow " + overlay.slow
    }
    Row {
        x: 14
        y: 40
        height: 60
        spacing: 2
        // A fixed number of bars, so that only their heights change each second.
        Repeater {
            model: 30
            Rectangle {
                readonly property int rate: overlay.history[index]
                anchors.bottom: parent.bottom
                width: 7
                height: rate < 0 ? 2 : Math.max(2, Math.min(60, rate))
                color: overlay.tone(rate)
            }
        }
    }
}
