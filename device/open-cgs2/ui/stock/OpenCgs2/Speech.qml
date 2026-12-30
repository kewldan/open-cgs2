import QtQml 2.14

// Says a line aloud: asks `voice` (voice/src/speech.rs) for it and plays the WAV it answers with
// through the alarms' player, which an alarm takes over. `voice` in sound.json is how loud, and
// `voice_night` in the quiet hours of ventilation.json; 0 is silent.
QtObject {
    id: speech
    readonly property string dir: "file:///run/open-cgs2/voice/"
    // The line asked for, by its number, and since when.
    property double n: 0
    property double since: 0
    property bool awaited: false
    property int volume: 0

    // It is being said, for so long.
    signal began(real seconds)

    function level() {
        return ringtoneManager.voiceVolume === 0 ? 0
            : ventilation.quiet(new Date()) ? ringtoneManager.voiceNightVolume : ringtoneManager.voiceVolume;
    }
    function say(text) {
        hush();
        volume = level();
        if (!text || volume === 0 || alarmManager.ringing !== 0 || ringtoneManager.isPlaying())
            return;
        since = Date.now();
        n = Math.max(since, n + 1);
        awaited = true;
        var x = new XMLHttpRequest();
        x.open("PUT", dir + "say");
        x.send(JSON.stringify({ n: n, text: text }));
    }
    function hush() {
        awaited = false;
        ringtoneManager.hush();
    }

    property Timer poll: Timer {
        interval: 50
        repeat: true
        running: speech.awaited
        onTriggered: {
            if (Date.now() - speech.since > 4000) {
                speech.awaited = false;
                return;
            }
            var x = new XMLHttpRequest();
            x.onreadystatechange = function() {
                if (x.readyState !== XMLHttpRequest.DONE || !speech.awaited)
                    return;
                var v = null;
                try {
                    v = JSON.parse(x.responseText);
                } catch (e) {}
                if (!v || v.n !== speech.n)
                    return;
                speech.awaited = false;
                if (alarmManager.ringing === 0 && ringtoneManager.speak(speech.dir + v.file, speech.volume))
                    speech.began(v.seconds);
            };
            x.open("GET", speech.dir + "said");
            x.send();
        }
    }

    // 1 градус, 2 градуса, 5 градусов, and 1.5 градуса.
    function count(value, one, few, many) {
        var n = Math.abs(value), d = n % 10, h = n % 100;
        return n % 1 ? few : d === 1 && h !== 11 ? one : d >= 2 && d <= 4 && (h < 12 || h > 14) ? few : many;
    }
    // "21.5" is said as "21 и 5".
    function number(value) {
        return (value < 0 ? "минус " : "") + String(Math.abs(value)).replace(".", " и ");
    }
    function amount(value, one, few, many) { return number(value) + " " + count(value, one, few, many); }
    function time(hour, minute) { return hour + ":" + (minute < 10 ? "0" : "") + minute; }
}
