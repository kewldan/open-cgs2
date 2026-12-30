import QtQuick 2.14
import QtMultimedia 5.14
import Qt.labs.settings 1.0

// The stock ringtoneManager, played through QtMultimedia. The ringtones are the firmware's own
// (/qingping/data/resources, eight of them), or the one built into the stock app where the firmware
// has none. An alarm starts at half its volume and swells to full in `swellSeconds`.
Item {
    id: manager
    property int overlimitVolume: 60
    property int alarmClockVolume: 100
    property int voiceVolume: 60
    property int voiceNightVolume: 20
    // What plays is a spoken answer, which anything else takes the place of.
    property bool speaking: false
    property int snoozeMinutes: 9
    property int swellSeconds: 15
    property var ringtones: []
    readonly property string builtInKey: "0961bb77"
    property string defaultRingtoneKey: ringtones.some(function(r) { return r.key === builtInKey; })
        ? builtInKey : (ringtones.length > 0 ? ringtones[0].key : "")
    readonly property url builtIn: Qt.resolvedUrl("../ringtones/")
    property url folder: "file:///qingping/data/resources/"

    function isPlaying() { return sound.playing; }
    function getRingtoneName(key) {
        for (var i = 0; i < ringtones.length; i++)
            if (ringtones[i].key === key)
                return ringtones[i].name;
        return ringtones.length > 0 ? ringtones[0].name : "";
    }

    // `key`'s ringtone; `loop` repeats it until stopPlay(), swelling as an alarm does.
    function playAlarmRintone(key, loop) {
        speaking = false;
        sound.stop();
        // One this firmware does not have would leave an alarm silent.
        var known = ringtones.some(function(r) { return r.key === key; });
        sound.source = folder + (known ? key : defaultRingtoneKey) + ".wav";
        sound.loops = loop ? SoundEffect.Infinite : 1;
        swell.stop();
        if (loop && swellSeconds > 0) {
            sound.volume = alarmClockVolume / 200;
            swell.to = alarmClockVolume / 100;
            swell.start();
        } else {
            sound.volume = alarmClockVolume / 100;
        }
        sound.play();
    }
    function playAlarmVolumeSound() { playAlarmRintone(defaultRingtoneKey, false); }
    function playOverlimitVolumeSound() {
        playAlarmRintone(defaultRingtoneKey, false);
        sound.volume = overlimitVolume / 100;
    }
    // Once, for the control panel.
    function test(kind, key) {
        playAlarmRintone(key, false);
        if (kind === "alert")
            sound.volume = overlimitVolume / 100;
    }
    function stopPlay() {
        speaking = false;
        swell.stop();
        sound.stop();
    }
    // By the same player as the ringtones, as the sound card takes one at a time: an alarm that
    // found it taken would be silent.
    function speak(url, volume) {
        if (sound.playing && !speaking)
            return false;
        stopPlay();
        speaking = true;
        sound.source = url;
        sound.loops = 1;
        sound.volume = volume / 100;
        sound.play();
        return true;
    }
    function hush() {
        if (speaking)
            stopPlay();
    }

    // The volume page's sliders set these; kept in sound.json.
    property Doc prefs: Doc {
        name: "sound"
        onReady: {
            var v = missing ? { alarm: old.alarmClockVolume, alert: old.overlimitVolume } : value;
            function pick(n, other) { return typeof n === "number" ? n : other; }
            manager.alarmClockVolume = pick(v.alarm, 100);
            manager.overlimitVolume = pick(v.alert, 60);
            manager.voiceVolume = pick(v.voice, 60);
            manager.voiceNightVolume = pick(v.voice_night, 20);
            manager.snoozeMinutes = pick(v.snooze_minutes, 9);
            manager.swellSeconds = pick(v.swell_seconds, 15);
            if (missing)
                put(v);
        }
    }
    Timer {
        id: saving
        interval: 250
        onTriggered: manager.prefs.put({ alarm: manager.alarmClockVolume, alert: manager.overlimitVolume })
    }
    onAlarmClockVolumeChanged: saving.restart()
    onOverlimitVolumeChanged: saving.restart()
    // Where they were before sound.json.
    Settings {
        id: old
        fileName: "/userdata/open-cgs2/ringtones.ini"
        property int alarmClockVolume: 100
        property int overlimitVolume: 60
    }

    SoundEffect {
        id: sound
    }
    NumberAnimation {
        id: swell
        target: sound
        property: "volume"
        duration: manager.swellSeconds * 1000
    }

    function load(from) {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            var list = [];
            try {
                list = JSON.parse(x.responseText).data.map(function(r) {
                    return { key: r.key, name: r.name_en };
                });
            } catch (e) {}
            if (list.length > 0) {
                folder = from;
                ringtones = list;
            } else if (from !== builtIn) {
                load(builtIn);
            }
        };
        x.open("GET", from + "ringtones.json");
        x.send();
    }

    Component.onCompleted: load(folder)
}
