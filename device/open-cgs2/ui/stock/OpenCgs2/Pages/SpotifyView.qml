import QtQuick 2.14
import QtGraphicalEffects 1.12
import Qing.Controls 1.0

// What Spotify plays: the cover, the track and its progress, with previous, play/pause and next
// (those three need Premium). /userdata/open-cgs2/spotify.json holds {"client_id",
// "client_secret", "refresh_token"}, written by scripts/spotify-auth.py. Asks every 4 s; between
// answers the progress runs on by itself, and a new track slides in.
Item {
    id: page
    implicitWidth: 720
    implicitHeight: 720

    property var config: null
    property string accessToken: ""
    property double tokenUntil: 0
    // {title, artist, album, cover, duration, progress, playing} or null when nothing plays.
    property var track: null
    property string trackId: ""
    property string notice: ""
    property real position: 0

    function restore() {}

    // The smallest cover still as large as the 300 px it is shown at, from Spotify's Fastly
    // CDN: i.scdn.co (Akamai), the address the API gives, does not answer from some networks.
    function coverUrl(images) {
        if (!images || !images.length)
            return "";
        var best = images[0];
        images.forEach(function(i) {
            if (i.width >= 300 && i.width < best.width)
                best = i;
        });
        return best.url.replace("https://i.scdn.co/image/", "https://image-cdn-fa.spotifycdn.com/image/");
    }

    function request(method, url, body, done) {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            var v = null;
            try {
                v = x.responseText ? JSON.parse(x.responseText) : null;
            } catch (e) {}
            if (done)
                done(x.status, v);
        };
        x.open(method, url);
        return x;
    }

    function withToken(then) {
        if (!config)
            return;
        if (accessToken && Date.now() < tokenUntil)
            return then();
        var x = request("POST", "https://accounts.spotify.com/api/token", null, function(status, v) {
            if (status === 200 && v && v.access_token) {
                accessToken = v.access_token;
                tokenUntil = Date.now() + (v.expires_in - 60) * 1000;
                notice = "";
                then();
            } else {
                notice = "Spotify did not take the saved login";
            }
        });
        x.setRequestHeader("Authorization", "Basic " + Qt.btoa(config.client_id + ":" + config.client_secret));
        x.setRequestHeader("Content-Type", "application/x-www-form-urlencoded");
        x.send("grant_type=refresh_token&refresh_token=" + encodeURIComponent(config.refresh_token));
    }

    function poll() {
        withToken(function() {
            var x = request("GET", "https://api.spotify.com/v1/me/player/currently-playing?additional_types=episode", null, function(status, v) {
                if (status === 401) {
                    accessToken = "";
                    return;
                }
                if (status === 204 || !v || !v.item) {
                    track = null;
                    return;
                }
                var it = v.item, images = it.album ? it.album.images : (it.images || []);
                var t = { title: it.name, artist: it.artists ? it.artists.map(function(a) { return a.name; }).join(", ") : (it.show ? it.show.name : ""),
                          album: it.album ? it.album.name : "", cover: coverUrl(images),
                          duration: it.duration_ms, progress: v.progress_ms, playing: v.is_playing };
                if (it.id !== trackId) {
                    trackId = it.id;
                    swap.restart();
                }
                track = t;
                run(t);
            });
            x.setRequestHeader("Authorization", "Bearer " + accessToken);
            x.send();
        });
    }

    // The progress bar runs from the last answer to the end of the track while playing.
    function run(t) {
        ticker.stop();
        position = t.progress;
        if (visible && t.playing && t.duration > t.progress) {
            ticker.from = t.progress;
            ticker.to = t.duration;
            ticker.duration = t.duration - t.progress;
            ticker.start();
        }
    }

    function control(method, what) {
        withToken(function() {
            var x = request(method, "https://api.spotify.com/v1/me/player/" + what, null, function(status) {
                notice = status === 403 ? "Controls need Spotify Premium" : "";
                later.restart();
            });
            x.setRequestHeader("Authorization", "Bearer " + accessToken);
            x.send();
        });
        if (what === "pause" || what === "play") {
            var t = Object.assign({}, track, { playing: what === "play", progress: position });
            track = t;
            run(t);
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
    Timer {
        id: later
        interval: 500
        onTriggered: page.poll()
    }
    // Off the screen nothing asks and the progress stands still (it would redraw the window 60
    // times a second from behind another page); the page asks again as it slides in.
    onVisibleChanged: if (!visible) ticker.stop()
    Timer {
        interval: 4000
        running: page.config !== null && page.visible
        repeat: true
        triggeredOnStart: true
        onTriggered: page.poll()
    }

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
            text: page.config ? page.notice : "Run scripts/spotify-auth.py on your computer"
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

        // Progress.
        Item {
            x: 30
            y: 440
            width: 660
            height: 60
            Rectangle {
                width: parent.width
                height: 8
                radius: 4
                color: "#ffffff"
                opacity: 0.15
            }
            Rectangle {
                width: page.track && page.track.duration > 0 ? parent.width * Math.min(1, page.position / page.track.duration) : 0
                height: 8
                radius: 4
                color: "#1ed760"
            }
            QText {
                y: 20
                font.pixelSize: 22
                opacity: 0.5
                text: page.clock(page.position)
            }
            QText {
                anchors.right: parent.right
                y: 20
                font.pixelSize: 22
                opacity: 0.5
                text: page.track ? page.clock(page.track.duration) : ""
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
                            page.control("PUT", page.track.playing ? "pause" : "play");
                        else
                            page.control("POST", modelData);
                    }
                }
            }
        }
    }

    Component.onCompleted: {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            try {
                var v = JSON.parse(x.responseText);
                if (v.client_id && v.client_secret && v.refresh_token)
                    config = v;
            } catch (e) {}
        };
        x.open("GET", "file:///userdata/open-cgs2/spotify.json");
        x.send();
    }
}
