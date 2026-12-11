import QtQuick 2.14
import QtMultimedia 5.14
import Qt.labs.settings 1.0

// The stock ringtoneManager, played through QtMultimedia. The ringtones are the firmware's own
// (/qingping/data/resources, eight of them), or the one built into the stock app where the firmware
// has none. An alarm starts at half its volume and swells to full in 15 seconds.
Item {
    id: manager
    property int overlimitVolume: 60
    property int alarmClockVolume: 100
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
        sound.stop();
        sound.source = folder + (key || defaultRingtoneKey) + ".wav";
        sound.loops = loop ? SoundEffect.Infinite : 1;
        swell.stop();
        if (loop) {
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
    function stopPlay() {
        swell.stop();
        sound.stop();
    }

    // The volume page's sliders set these; kept across restarts.
    Settings {
        fileName: "/userdata/open-cgs2/ringtones.ini"
        property alias alarmClockVolume: manager.alarmClockVolume
        property alias overlimitVolume: manager.overlimitVolume
    }

    SoundEffect {
        id: sound
    }
    NumberAnimation {
        id: swell
        target: sound
        property: "volume"
        duration: 15000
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
