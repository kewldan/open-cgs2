import QtQuick 2.14
import QtQuick.Particles 2.14
import Qing.Controls 1.0

// New Year over the whole screen: the last ten seconds of the year counted down, then fireworks
// with the new year's number for the first quarter of an hour. Rockets rise trailing sparks and
// burst into a sphere of glowing stars in one colour, which fall a little and fade; bursts come
// one after another at random, with now and then a double. A tap puts the screen back.
// Shown early when `/userdata/open-cgs2/fireworks` has anything in it, to try it.
Item {
    id: show
    property bool forced: false
    // The control panel can do without the New Year's.
    property bool newYear: true
    property bool dismissed: false
    property int countdown: 0
    property int year: new Date().getFullYear()
    readonly property bool playing: forced || festive
    property bool festive: false
    // The last two minutes of the year, when the clock is watched closely for the countdown.
    property bool eve: false
    visible: opacity > 0
    opacity: (playing || countdown > 0) && !dismissed ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: 600; easing.type: Easing.InOutQuad } }

    readonly property var palette: ["#ff3b5c", "#ffb02e", "#ffe14d", "#3ee07b", "#2ec5ff", "#7a6bff", "#ff5ce1", "#ffffff"]

    function check() {
        var now = new Date();
        var m = now.getMonth(), d = now.getDate(), h = now.getHours(), min = now.getMinutes(), s = now.getSeconds();
        countdown = newYear && m === 11 && d === 31 && h === 23 && min === 59 && s >= 50 ? 60 - s : 0;
        festive = newYear && m === 0 && d === 1 && h === 0 && min < 15;
        eve = m === 11 && d === 31 && h === 23 && min >= 58;
        year = festive || forced ? now.getFullYear() + (m === 11 ? 1 : 0) : now.getFullYear() + 1;
        if (!festive && countdown === 0 && !forced)
            dismissed = false;
    }

    // From the control panel: until a tap, or for three minutes, as they keep the GPU busy.
    function play(on) {
        forced = on;
        dismissed = !on;
        check();
        if (on)
            over.restart();
    }
    Timer {
        id: over
        interval: 180000
        onTriggered: show.forced = false
    }

    // Four times a second only around the show; the rest of the year a look every 20 s is enough
    // to notice the eve in time.
    Timer {
        interval: show.eve || show.playing ? 250 : 20000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: show.check()
    }

    Rectangle {
        anchors.fill: parent
        color: "black"
    }

    MouseArea {
        anchors.fill: parent
        enabled: show.visible
        onClicked: {
            show.dismissed = true;
            show.forced = false;
        }
    }

    // The countdown's last seconds, each one growing in and fading.
    QNumber {
        id: count
        anchors.centerIn: parent
        font.pixelSize: 360
        text: show.countdown
        visible: show.countdown > 0
        onTextChanged: if (visible) tick.restart()
        ParallelAnimation {
            id: tick
            NumberAnimation { target: count; property: "scale"; from: 1.4; to: 0.9; duration: 950; easing.type: Easing.OutCubic }
            NumberAnimation { target: count; property: "opacity"; from: 1; to: 0.25; duration: 950; easing.type: Easing.InQuad }
        }
    }

    ParticleSystem {
        id: sky
        anchors.fill: parent
        running: show.playing && show.visible
    }

    // Sparks: the bursts' stars and the rockets' trails, coloured as each is born.
    ImageParticle {
        id: stars
        system: sky
        groups: ["star"]
        source: "qrc:///particleresources/glowdot.png"
        color: "#ffffff"
        colorVariation: 0.08
        alpha: 1
        alphaVariation: 0.2
        entryEffect: ImageParticle.None
    }
    ImageParticle {
        system: sky
        groups: ["trail"]
        source: "qrc:///particleresources/glowdot.png"
        color: "#ffd9a0"
        alpha: 0.7
    }
    ImageParticle {
        system: sky
        groups: ["glitter"]
        source: "qrc:///particleresources/star.png"
        color: "#ffffff"
        colorVariation: 0.2
        alpha: 0.9
        rotationVariation: 180
    }

    Gravity {
        system: sky
        groups: ["star", "glitter"]
        magnitude: 70
        angle: 90
    }
    Friction {
        system: sky
        groups: ["star"]
        factor: 1.4
    }

    // A burst: a sphere of stars, and a few glitters lasting longer.
    Emitter {
        id: burst
        system: sky
        group: "star"
        enabled: false
        lifeSpan: 1700
        lifeSpanVariation: 400
        size: 22
        sizeVariation: 6
        endSize: 4
        velocity: AngleDirection { angleVariation: 180; magnitude: 260; magnitudeVariation: 40 }
    }
    Emitter {
        id: glitter
        system: sky
        group: "glitter"
        enabled: false
        lifeSpan: 2600
        lifeSpanVariation: 600
        size: 14
        endSize: 2
        velocity: AngleDirection { angleVariation: 180; magnitude: 120; magnitudeVariation: 80 }
    }
    // A rocket: rises from the bottom to where it bursts, dropping sparks behind it.
    Component {
        id: rocketComponent
        Item {
            id: rocket
            property real toX: 0
            property real toY: 0
            property color tint: "white"
            x: toX + (Math.random() - 0.5) * 80
            y: show.height
            Emitter {
                system: sky
                group: "trail"
                width: 4
                height: 4
                emitRate: 110
                lifeSpan: 500
                lifeSpanVariation: 150
                size: 10
                endSize: 2
                velocity: AngleDirection { angle: 90; angleVariation: 25; magnitude: 40 }
            }
            ParallelAnimation {
                running: true
                NumberAnimation { target: rocket; property: "x"; to: rocket.toX; duration: 900; easing.type: Easing.OutQuad }
                NumberAnimation { target: rocket; property: "y"; to: rocket.toY; duration: 900; easing.type: Easing.OutQuad }
                onFinished: {
                    stars.color = rocket.tint;
                    burst.burst(110, rocket.toX, rocket.toY);
                    glitter.burst(26, rocket.toX, rocket.toY);
                    flash.at(rocket.toX, rocket.toY, rocket.tint);
                    rocket.destroy();
                }
            }
        }
    }

    function launch() {
        rocketComponent.createObject(show, {
            toX: 110 + Math.random() * (width - 220),
            toY: 110 + Math.random() * (height * 0.5),
            tint: palette[Math.floor(Math.random() * palette.length)]
        });
    }

    Timer {
        running: sky.running
        repeat: true
        interval: 700
        triggeredOnStart: true
        onTriggered: {
            interval = 500 + Math.random() * 700;
            show.launch();
            if (Math.random() < 0.3)
                show.launch();
        }
    }

    // The sky lit for a moment by each burst.
    Rectangle {
        id: flash
        anchors.fill: parent
        opacity: 0
        function at(x, y, c) {
            color = c;
            glow.restart();
        }
        NumberAnimation on opacity { id: glow; running: false; from: 0.14; to: 0; duration: 450; easing.type: Easing.OutQuad }
    }

    Column {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 70
        spacing: 0
        opacity: show.playing ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 1200 } }
        QNumber {
            anchors.horizontalCenter: parent.horizontalCenter
            font.pixelSize: 150
            text: show.year
        }
        QText {
            anchors.horizontalCenter: parent.horizontalCenter
            font.pixelSize: 34
            opacity: 0.8
            text: "Happy New Year"
        }
    }

    Component.onCompleted: {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState === XMLHttpRequest.DONE && x.responseText.trim() !== "")
                show.forced = true;
        };
        x.open("GET", "file:///userdata/open-cgs2/fireworks");
        x.send();
    }
}
