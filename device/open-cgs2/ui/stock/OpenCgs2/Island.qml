import QtQuick 2.14
import QtGraphicalEffects 1.12
import Qt.labs.settings 1.0
import Qing.Controls 1.0
import "island"

// The island: a black pill at the top of the main pages that shows what is going on, one thing at
// a time, most pressing first: an update (update.sh), a snoozed alarm, what Spotify plays, CO2 past
// the window limit. It grows into a card for a few seconds when something new happens and on a
// tap, and shrinks back; a long press, or a tap on the page dots when there is no island, listens to
// a voice command (Voice.qml). Between sizes it moves on a spring, and its content fades and scales over.
// Hidden away from the main pages (stock main.qml and MainPage.qml bind windowDepth and mainDepth,
// patched in by stockui) and while the screen is off.
Item {
    id: island
    width: 720
    height: 200

    // The stock stacks' depths: 1 and 1 on the main pages.
    property int windowDepth: 1
    property int mainDepth: 1
    property bool expanded: false
    // /run/open-cgs2/update.json: {state, version, from, at}.
    property var update: null
    property double now: Date.now()
    readonly property int co2Limit: ventilation.limit
    // Which kinds may show (ui.json).
    readonly property var kinds: uiPrefs.island
    readonly property bool updateBusy: update !== null && ["downloading", "installing", "restarting"].indexOf(update.state) >= 0
    readonly property int progress: updateBusy && update.progress ? update.progress : 0

    readonly property var snoozed: alarmManager.delayedAlarms.length ? alarmManager.delayedAlarms[0] : null
    readonly property real co2: airdataController.airCO2.rawValue === undefined || airdataController.airCO2.rawValue === null ? 0 : airdataController.airCO2.rawValue
    readonly property bool updateShown: update !== null && (
        ["downloading", "installing", "restarting"].indexOf(update.state) >= 0 ||
        (update.state === "done" && now / 1000 - update.at < 600 && seen.updateAt !== update.at) ||
        (update.state === "failed" && now / 1000 - update.at < 600 && seen.updateAt !== update.at))
    // What is shown: "voice", "update", "alarm", "music", "co2" or "".
    readonly property string kind: voice.active ? "voice" : updateShown && kinds.update ? "update" : snoozed && kinds.alarm ? "alarm" : spotify.playing && kinds.music ? "music" : co2 >= co2Limit && kinds.co2 ? "co2" : ""
    readonly property bool allowed: windowDepth === 1 && mainDepth === 1 && screenManager.isScreenOn
    readonly property bool shown: kind !== "" && allowed
    onAllowedChanged: if (!allowed) voice.stop()
    // The Spotify page shows the same music, so there the island grows for it only on a tap.
    readonly property bool onMusicPage: kind === "music" && spotify.pageVisible
    // Changes when there is something new to show: the island grows for a moment.
    readonly property string news: kind + "|" + (kind === "update" ? update.state : kind === "music" ? spotify.trackId : kind === "alarm" ? snoozed.alarmId : "")

    readonly property color accent: kind === "voice" ? (voice.phase === "answer" && !voice.good ? "#ff9f0a" : "#64d2ff")
        : kind === "music" ? "#1ed760"
        : kind === "alarm" ? "#ff9f0a"
        : kind === "co2" ? "#ffc22d"
        : update && update.state === "failed" ? "#ff453a"
        : update && update.state === "done" ? "#32d74b" : "#2d9bff"

    function clock(ms) {
        var s = Math.max(0, Math.floor(ms / 1000));
        return Math.floor(s / 60) + ":" + (s % 60 < 10 ? "0" : "") + s % 60;
    }
    function hhmm(t) {
        var d = new Date(t);
        return d.getHours() + ":" + (d.getMinutes() < 10 ? "0" : "") + d.getMinutes();
    }

    Settings {
        id: seen
        fileName: "/userdata/open-cgs2/island.ini"
        // The update result already looked at, by its time.
        property double updateAt: 0
    }

    // What was last shown besides the voice: after a command it is no news.
    property string told: ""
    onNewsChanged: {
        if (kind === "voice") {
            glow.restart();
            return;
        }
        if (news === told)
            return;
        told = news;
        if (!shown)
            return;
        // Not by onMusicPage, which may not have followed `kind` yet.
        if (kind === "music" && spotify.pageVisible) {
            // Nor does the card of what was shown before stay open.
            expanded = false;
            return;
        }
        expanded = true;
        collapse.interval = 4000;
        collapse.restart();
        glow.restart();
    }
    onShownChanged: if (!shown) expanded = false
    onOnMusicPageChanged: if (onMusicPage) expanded = false
    Timer {
        id: collapse
        interval: 4000
        onTriggered: island.expanded = false
    }
    // Seconds for the alarm's countdown and the music's progress, only while they are on show.
    Timer {
        interval: 1000
        repeat: true
        running: island.shown && (island.kind === "alarm" || island.kind === "music" && island.expanded)
        onTriggered: island.now = Date.now()
    }
    // What moves with the music, the bars and the turning cover, moves on one beat 15 times a second:
    // each step draws the whole window again, and at 60 a second it would do so for as long as
    // anything plays. It rests during a swipe.
    property int beat: 0
    Timer {
        interval: 66
        repeat: true
        running: island.shown && (island.kind === "music" || island.kind === "voice" && voice.phase !== "answer") && !uiPrefs.swiping
        onTriggered: island.beat++
    }
    Timer {
        interval: island.update && ["downloading", "installing", "restarting"].indexOf(island.update.state) >= 0 ? 2000 : 15000
        repeat: true
        running: screenManager.isScreenOn
        triggeredOnStart: true
        onTriggered: {
            island.now = Date.now();
            var x = new XMLHttpRequest();
            x.onreadystatechange = function() {
                if (x.readyState !== XMLHttpRequest.DONE)
                    return;
                try {
                    var v = JSON.parse(x.responseText);
                    if (!island.update || v.state !== island.update.state || v.at !== island.update.at)
                        island.update = v;
                } catch (e) {}
            };
            x.open("GET", "file:///run/open-cgs2/update.json");
            x.send();
        }
    }

    // The pill.
    readonly property size compactSize: Qt.size(kind === "update" ? 260 : kind === "alarm" ? 210 : kind === "co2" ? 220 : 200, 50)
    readonly property size expandedSize: Qt.size(580, kind === "music" ? 160 : kind === "update" && updateBusy ? 140 : 124)
    readonly property size size: !shown ? Qt.size(60, 18) : expanded || kind === "voice" ? expandedSize : compactSize

    // A ring that leaves the pill when it grows.
    Rectangle {
        id: ring
        anchors.centerIn: pill
        width: pill.width
        height: pill.height
        radius: pill.radius
        color: "transparent"
        border.width: 3
        border.color: island.accent
        opacity: 0
        SequentialAnimation {
            id: glow
            PauseAnimation { duration: 120 }
            ParallelAnimation {
                NumberAnimation { target: ring; property: "opacity"; from: 0.7; to: 0; duration: 900; easing.type: Easing.OutCubic }
                NumberAnimation { target: ring; property: "scale"; from: 1; to: 1.12; duration: 900; easing.type: Easing.OutCubic }
            }
        }
    }

    // The page dots, while there is no island over them.
    MouseArea {
        anchors.horizontalCenter: parent.horizontalCenter
        width: 260
        height: 72
        enabled: island.allowed && !island.shown
        visible: enabled
        onClicked: voice.start()
    }

    Rectangle {
        id: pill
        x: (island.width - width) / 2
        y: 12
        width: island.size.width
        height: island.size.height
        radius: Math.min(height / 2, 44)
        color: "#000000"
        border.width: 1
        border.color: "#26ffffff"
        opacity: island.shown ? 1 : 0
        visible: opacity > 0
        Behavior on width { SpringAnimation { spring: 3.2; damping: 0.26; epsilon: 0.4 } }
        Behavior on height { SpringAnimation { spring: 3.2; damping: 0.3; epsilon: 0.4 } }
        Behavior on opacity { NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }

        MouseArea {
            anchors.fill: parent
            anchors.margins: -10
            enabled: island.shown
            pressAndHoldInterval: 450
            onPressAndHold: voice.start()
            onClicked: {
                if (island.kind === "voice") {
                    voice.stop();
                    return;
                }
                if (island.kind === "update" && ["done", "failed"].indexOf(island.update.state) >= 0 && island.expanded) {
                    seen.updateAt = island.update.at;
                    return;
                }
                island.expanded = !island.expanded;
                collapse.interval = 6000;
                if (island.expanded)
                    collapse.restart();
            }
        }

        // Each kind's compact and expanded faces, faded and scaled in and out.
        Item {
            anchors.fill: parent
            clip: true

            // A voice command.
            Face {
                active: island.kind === "voice"
                Equalizer {
                    x: 36
                    anchors.verticalCenter: parent.verticalCenter
                    visible: voice.phase !== "answer"
                    ink: island.accent
                    opacity: voice.phase === "listening" ? 1 : 0.4
                    beat: voice.phase === "listening" ? island.beat : -1
                }
                Rectangle {
                    x: 42
                    anchors.verticalCenter: parent.verticalCenter
                    width: 20
                    height: 20
                    radius: 10
                    visible: voice.phase === "answer"
                    color: island.accent
                }
                Column {
                    x: 92
                    anchors.verticalCenter: parent.verticalCenter
                    width: 460
                    spacing: 4
                    QText {
                        width: parent.width
                        font.pixelSize: 28
                        font.weight: Font.Medium
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: voice.phase === "listening" ? "Слушаю…" : voice.phase === "thinking" ? "Думаю…" : voice.phase === "answer" ? voice.title : "Секунду…"
                    }
                    QText {
                        width: parent.width
                        font.pixelSize: 20
                        opacity: 0.6
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        visible: text !== ""
                        text: voice.phase === "answer" ? voice.detail : voice.phase === "thinking" ? voice.quote : ""
                    }
                }
            }

            // Music.
            Face {
                active: island.kind === "music" && !island.expanded
                Cover {
                    x: 9
                    anchors.verticalCenter: parent.verticalCenter
                    size: 32
                    radius: 16
                    // A turn in 12 seconds.
                    angle: island.beat * 1.98 % 360
                    source: spotify.track ? spotify.track.cover : ""
                }
                Equalizer {
                    anchors.right: parent.right
                    anchors.rightMargin: 18
                    anchors.verticalCenter: parent.verticalCenter
                    beat: spotify.playing && island.shown ? island.beat : -1
                }
            }
            Face {
                active: island.kind === "music" && island.expanded
                Cover {
                    x: 20
                    y: 20
                    size: 120
                    radius: 22
                    source: spotify.track ? spotify.track.cover : ""
                }
                Column {
                    x: 160
                    y: 24
                    width: 330
                    spacing: 4
                    QText {
                        width: parent.width
                        font.pixelSize: 28
                        font.weight: Font.Medium
                        elide: Text.ElideRight
                        text: spotify.track ? spotify.track.title : ""
                    }
                    QText {
                        width: parent.width
                        font.pixelSize: 22
                        opacity: 0.6
                        elide: Text.ElideRight
                        text: spotify.track ? spotify.track.artist : ""
                    }
                }
                Equalizer {
                    x: 510
                    y: 30
                    beat: spotify.playing && island.shown ? island.beat : -1
                }
                // Progress, from the island's own clock.
                Item {
                    x: 160
                    y: 104
                    width: 390
                    height: 30
                    readonly property real fraction: spotify.track && spotify.track.duration > 0 ? (island.now, spotify.positionNow() / spotify.track.duration) : 0
                    Rectangle {
                        width: parent.width
                        height: 6
                        radius: 3
                        color: "#ffffff"
                        opacity: 0.2
                    }
                    Rectangle {
                        width: parent.width * parent.fraction
                        height: 6
                        radius: 3
                        color: "#1ed760"
                        Behavior on width { enabled: island.expanded; NumberAnimation { duration: 1000 } }
                    }
                    QText {
                        y: 12
                        font.pixelSize: 18
                        opacity: 0.5
                        text: spotify.track ? island.clock((island.now, spotify.positionNow())) : ""
                    }
                    QText {
                        anchors.right: parent.right
                        y: 12
                        font.pixelSize: 18
                        opacity: 0.5
                        text: spotify.track ? island.clock(spotify.track.duration) : ""
                    }
                }
            }

            // Update.
            Face {
                active: island.kind === "update" && !island.expanded
                Badge {
                    x: 11
                    anchors.verticalCenter: parent.verticalCenter
                    phase: island.update ? island.update.state : ""
                    progress: island.progress
                    accent: island.accent
                }
                QText {
                    anchors.right: parent.right
                    anchors.rightMargin: 22
                    anchors.verticalCenter: parent.verticalCenter
                    font.pixelSize: 22
                    font.weight: Font.Medium
                    color: island.accent
                    text: !island.update ? "" : island.update.state === "done" ? "Updated" : island.update.state === "failed" ? "Update failed" : island.progress > 0 ? "Updating " + island.progress + "%" : "Updating"
                }
            }
            Face {
                active: island.kind === "update" && island.expanded
                Badge {
                    x: 26
                    anchors.verticalCenter: parent.verticalCenter
                    size: 64
                    phase: island.update ? island.update.state : ""
                    progress: island.progress
                    accent: island.accent
                }
                Column {
                    x: 112
                    anchors.verticalCenter: parent.verticalCenter
                    width: 440
                    spacing: 4
                    QText {
                        font.pixelSize: 28
                        font.weight: Font.Medium
                        text: !island.update ? "" : {
                            "downloading": "Downloading the update · " + island.progress + "%",
                            "installing": "Installing the update · " + island.progress + "%",
                            "restarting": "Restarting",
                            "done": "Up to date",
                            "failed": "The update did not work"
                        }[island.update.state] || ""
                    }
                    QText {
                        width: parent.width
                        font.pixelSize: 20
                        opacity: 0.6
                        elide: Text.ElideMiddle
                        text: !island.update ? "" : island.update.state === "failed" ? "Still on " + island.update.from : island.update.version
                    }
                    // The share done, while it works.
                    Item {
                        width: parent.width
                        height: 14
                        visible: island.updateBusy
                        Rectangle {
                            y: 6
                            width: parent.width
                            height: 6
                            radius: 3
                            color: "#ffffff"
                            opacity: 0.2
                        }
                        Rectangle {
                            y: 6
                            width: parent.width * island.progress / 100
                            height: 6
                            radius: 3
                            color: island.accent
                            Behavior on width { NumberAnimation { duration: 1800; easing.type: Easing.OutCubic } }
                        }
                    }
                }
            }

            // A snoozed alarm.
            Face {
                active: island.kind === "alarm" && !island.expanded
                Image {
                    x: 18
                    anchors.verticalCenter: parent.verticalCenter
                    source: "../modules/alarm/icon_alarm_small.png"
                }
                QText {
                    anchors.right: parent.right
                    anchors.rightMargin: 22
                    anchors.verticalCenter: parent.verticalCenter
                    font.pixelSize: 24
                    font.weight: Font.Medium
                    color: island.accent
                    text: island.snoozed ? island.clock(island.snoozed.at - island.now) : ""
                }
            }
            Face {
                active: island.kind === "alarm" && island.expanded
                Column {
                    x: 30
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4
                    QText {
                        font.pixelSize: 28
                        font.weight: Font.Medium
                        text: "Alarm snoozed"
                    }
                    QText {
                        font.pixelSize: 20
                        opacity: 0.6
                        text: island.snoozed ? "Rings again at " + island.hhmm(island.snoozed.at) : ""
                    }
                }
                QText {
                    anchors.right: stop.left
                    anchors.rightMargin: 24
                    anchors.verticalCenter: parent.verticalCenter
                    font.pixelSize: 40
                    font.weight: Font.Light
                    color: island.accent
                    text: island.snoozed ? island.clock(island.snoozed.at - island.now) : ""
                }
                Rectangle {
                    id: stop
                    anchors.right: parent.right
                    anchors.rightMargin: 22
                    anchors.verticalCenter: parent.verticalCenter
                    width: 110
                    height: 60
                    radius: 30
                    color: "#3a3a3c"
                    scale: stopTap.pressed ? 0.92 : 1
                    Behavior on scale { NumberAnimation { duration: 120 } }
                    QText {
                        anchors.centerIn: parent
                        font.pixelSize: 22
                        text: "Stop"
                    }
                    MouseArea {
                        id: stopTap
                        anchors.fill: parent
                        anchors.margins: -8
                        onClicked: if (island.snoozed) alarmManager.skipDelayedAlarm(island.snoozed.alarmId)
                    }
                }
            }

            // CO2 past the limit.
            Face {
                active: island.kind === "co2" && !island.expanded
                Pulse {
                    x: 20
                    anchors.verticalCenter: parent.verticalCenter
                    color: island.accent
                    live: island.shown && island.kind === "co2"
                }
                QText {
                    anchors.right: parent.right
                    anchors.rightMargin: 22
                    anchors.verticalCenter: parent.verticalCenter
                    font.pixelSize: 22
                    font.weight: Font.Medium
                    color: island.accent
                    text: "CO2 " + Math.round(island.co2)
                }
            }
            Face {
                active: island.kind === "co2" && island.expanded
                Pulse {
                    x: 34
                    anchors.verticalCenter: parent.verticalCenter
                    color: island.accent
                    size: 22
                    live: island.shown && island.kind === "co2"
                }
                Column {
                    x: 80
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4
                    QText {
                        font.pixelSize: 28
                        font.weight: Font.Medium
                        text: "Open a window"
                    }
                    QText {
                        font.pixelSize: 20
                        opacity: 0.6
                        text: "CO2 is " + Math.round(island.co2) + " ppm, above " + island.co2Limit
                    }
                }
            }
        }
    }
}
