import QtQuick 2.14
import QtMultimedia 5.14

// The stock ringtoneManager: the stock app's ringtones (ringtones/ringtones.json), played through
// QtMultimedia. An alarm starts quiet and swells to its volume over half a minute.
Item {
    id: manager
    property int overlimitVolume: 60
    property int alarmClockVolume: 80
    property var ringtones: []
    property string defaultRingtoneKey: ringtones.length > 0 ? ringtones[0].key : ""
    readonly property url folder: Qt.resolvedUrl("../ringtones/")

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
            sound.volume = 0.15;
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

    SoundEffect {
        id: sound
    }
    NumberAnimation {
        id: swell
        target: sound
        property: "volume"
        duration: 30000
    }

    Component.onCompleted: {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            try {
                ringtones = JSON.parse(x.responseText).data.map(function(r) {
                    return { key: r.key, name: r.name_en };
                });
            } catch (e) {}
        };
        x.open("GET", folder + "ringtones.json");
        x.send();
    }
}
