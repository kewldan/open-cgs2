import QtQuick 2.14
import QtGraphicalEffects 1.12
import Qing.Controls 1.0

// What Spotify plays (Spotify.qml asks): the cover, the track and its progress, which a tap or a
// drag moves, with previous, play/pause and next (those need Premium). Between answers the progress
// runs on by itself, and a new track slides in.
Item {
    id: page
    implicitWidth: 720
    implicitHeight: 720

    readonly property var track: spotify.track
    readonly property var config: spotify.config
    property real position: 0
    // Where a drag on the progress bar is, or -1.
    property real dragTo: -1

    function restore() {}

    // The progress bar runs from where the track is to its end while playing and on the screen.
    function run() {
        ticker.stop();
        position = spotify.positionNow();
        if (visible && track && track.playing && track.duration > position) {
            ticker.from = position;
            ticker.to = track.duration;
            ticker.duration = track.duration - position;
            ticker.start();
        }
    }

    function clock(ms) {
        var s = Math.floor(ms / 1000);
        return Math.floor(s / 60) + ":" + (s % 60 < 10 ? "0" : "") + s % 60;
    }

    NumberAnimation {
        id: ticker
        target: page
        property: "position"
    }
    onTrackChanged: run()
    Connections {
        target: spotify
        function onTrackIdChanged() { swap.restart(); }
    }
    // Off the screen the progress stands still (it would redraw the window 60 times a second from
    // behind another page); Spotify is asked more often while the page shows.
    onVisibleChanged: {
        spotify.pageVisible = visible;
        if (visible)
            run();
        else
            ticker.stop();
    }
    Component.onCompleted: spotify.pageVisible = visible

    SequentialAnimation {
        id: swap
        ParallelAnimation {
            NumberAnimation { target: content; property: "opacity"; to: 0; duration: 140 }
            NumberAnimation { target: content; property: "shift"; to: -30; duration: 140 }
        }
        PropertyAction { target: content; property: "shift"; value: 40 }
        ParallelAnimation {
            NumberAnimation { target: content; property: "opacity"; to: 1; duration: 320; easing.type: Easing.OutCubic }
            NumberAnimation { target: content; property: "shift"; to: 0; duration: 420; easing.type: Easing.OutCubic }
        }
    }

    // Nothing to show: not set up, or nothing playing.
    Column {
        anchors.centerIn: parent
        spacing: 16
        visible: !page.track
        QText {
            anchors.horizontalCenter: parent.horizontalCenter
            font.pixelSize: 40
            text: page.config ? "Nothing playing" : "Spotify is not set up"
        }
        QText {
            anchors.horizontalCenter: parent.horizontalCenter
            font.pixelSize: 24
            opacity: 0.5
            text: page.config ? spotify.notice : "Run scripts/spotify-auth.py on your computer"
        }
    }

    Item {
        id: content
        property real shift: 0
        anchors.fill: parent
        visible: page.track !== null
        transform: Translate { x: content.shift }

        Image {
            id: cover
            x: 30
            y: 100
            width: 300
            height: 300
            sourceSize: Qt.size(300, 300)
            source: page.track ? page.track.cover : ""
            asynchronous: true
            visible: false
        }
        Rectangle {
            id: mask
            anchors.fill: cover
            radius: 24
            visible: false
        }
        OpacityMask {
            anchors.fill: cover
            source: cover
            maskSource: mask
            opacity: cover.status === Image.Ready ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: 300 } }
        }
        Rectangle {
            anchors.fill: cover
            radius: 24
            color: "#ffffff"
            opacity: cover.status === Image.Ready ? 0 : 0.08
        }

        Column {
            x: 360
            y: 112
            width: 330
            spacing: 10
            QText {
                width: parent.width
                font.pixelSize: 24
                opacity: 0.5
                text: page.track && page.track.playing ? "Now playing" : "Paused"
            }
            QText {
                width: parent.width
                font.pixelSize: 38
                font.weight: Font.Medium
                wrapMode: Text.WordWrap
                maximumLineCount: 3
                elide: Text.ElideRight
                text: page.track ? page.track.title : ""
            }
            QText {
                width: parent.width
                font.pixelSize: 28
                opacity: 0.7
                text: page.track ? page.track.artist : ""
            }
            QText {
                width: parent.width
                font.pixelSize: 22
                opacity: 0.4
                text: page.track ? page.track.album : ""
            }
        }

        // Progress: a tap or a drag along it seeks.
        Item {
            id: progress
            x: 30
            y: 440
            width: 660
            height: 60
            readonly property real shown: page.dragTo >= 0 ? page.dragTo : page.position
            readonly property real fraction: page.track && page.track.duration > 0 ? Math.min(1, shown / page.track.duration) : 0
            Rectangle {
                width: parent.width
                height: seekArea.pressed ? 12 : 8
                y: seekArea.pressed ? -2 : 0
                radius: height / 2
                color: "#ffffff"
                opacity: 0.15
                Behavior on height { NumberAnimation { duration: 120 } }
            }
            Rectangle {
                width: parent.width * progress.fraction
                height: seekArea.pressed ? 12 : 8
                y: seekArea.pressed ? -2 : 0
                radius: height / 2
                color: "#1ed760"
                Behavior on height { NumberAnimation { duration: 120 } }
            }
            Rectangle {
                x: parent.width * progress.fraction - width / 2
                y: 4 - height / 2
                width: 24
                height: 24
                radius: 12
                color: "#ffffff"
                scale: seekArea.pressed ? 1 : 0
                Behavior on scale { NumberAnimation { duration: 160; easing.type: Easing.OutBack } }
            }
            QText {
                y: 20
                font.pixelSize: 22
                opacity: 0.5
                text: page.clock(progress.shown)
            }
            QText {
                anchors.right: parent.right
                y: 20
                font.pixelSize: 22
                opacity: 0.5
                text: page.track ? page.clock(page.track.duration) : ""
            }
            MouseArea {
                id: seekArea
                anchors.fill: parent
                anchors.topMargin: -30
                preventStealing: true
                function at(mx) { return page.track ? Math.max(0, Math.min(1, mx / width)) * page.track.duration : 0; }
                onPressed: page.dragTo = at(mouse.x)
                onPositionChanged: page.dragTo = at(mouse.x)
                onReleased: {
                    var to = page.dragTo;
                    page.dragTo = -1;
                    if (to >= 0)
                        spotify.seek(to);
                }
                onCanceled: page.dragTo = -1
            }
        }
    }

    // Controls.
    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 540
        spacing: 60
        visible: page.track !== null
        Repeater {
            model: ["previous", "toggle", "next"]
            delegate: Item {
                width: modelData === "toggle" ? 130 : 100
                height: 130
                Rectangle {
                    anchors.centerIn: parent
                    width: parent.width
                    height: width
                    radius: width / 2
                    color: modelData === "toggle" ? "#ffffff" : "#262626"
                    scale: tap.pressed ? 0.9 : 1
                    Behavior on scale { NumberAnimation { duration: 120 } }
                }
                // The icon: a triangle and a bar for skips, a triangle or two bars for play. A Canvas,
                // as the device's Shape left the skip triangle out.
                Canvas {
                    id: icon
                    anchors.centerIn: parent
                    width: 44
                    height: 44
                    readonly property color ink: modelData === "toggle" ? "#000000" : "#ffffff"
                    readonly property bool playing: page.track !== null && page.track.playing
                    onInkChanged: requestPaint()
                    onPlayingChanged: requestPaint()
                    onPaint: {
                        var c = getContext("2d");
                        c.reset();
                        if (modelData === "previous") {
                            c.translate(44, 0);
                            c.scale(-1, 1);
                        }
                        c.fillStyle = ink;
                        function poly(points) {
                            c.beginPath();
                            c.moveTo(points[0][0], points[0][1]);
                            for (var k = 1; k < points.length; k++)
                                c.lineTo(points[k][0], points[k][1]);
                            c.closePath();
                            c.fill();
                        }
                        if (modelData !== "toggle") {
                            poly([[4, 6], [30, 22], [4, 38]]);
                            poly([[32, 6], [39, 6], [39, 38], [32, 38]]);
                        } else if (playing) {
                            poly([[6, 2], [18, 2], [18, 42], [6, 42]]);
                            poly([[26, 2], [38, 2], [38, 42], [26, 42]]);
                        } else {
                            poly([[10, 2], [42, 22], [10, 42]]);
                        }
                    }
                }
                MouseArea {
                    id: tap
                    anchors.fill: parent
                    onClicked: {
                        if (modelData === "toggle")
                            spotify.control("PUT", page.track.playing ? "pause" : "play");
                        else
                            spotify.control("POST", modelData);
                    }
                }
            }
        }
    }

    // Why the last tap did nothing, if Spotify said.
    QText {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 680
        font.pixelSize: 22
        color: "#ffc22d"
        visible: page.track !== null && spotify.notice !== ""
        text: spotify.notice
    }
}
