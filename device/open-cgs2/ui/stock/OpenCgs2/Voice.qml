import QtQml 2.14

// Voice commands: asks `voice` (voice/src/main.rs) for a phrase, follows it and does what it asks
// for. The island shows it: `phase` is "" at rest, then "opening", "listening", "thinking" and
// "answer" with `title` and `detail`. The phrases are Russian, and so are the answers.
QtObject {
    id: voice
    property string phase: ""
    readonly property bool active: phase !== ""
    property bool good: true
    property string title: ""
    property string detail: ""
    readonly property string dir: "file:///run/open-cgs2/voice/"
    property string plugFile: "file:///run/open-cgs2/plug.json"
    property string backlight: "file:///sys/class/backlight/backlight/brightness"
    // The phrase asked for, by its number, and since when.
    property double n: 0
    property string quote: ""

    function start() {
        if (active || alarmManager.ringing !== 0)
            return;
        n = Math.max(Date.now(), n + 1);
        quote = "";
        phase = "opening";
        ask("listen");
    }
    // A tap while it listens, or the island out of sight.
    function stop() {
        if (phase === "opening" || phase === "listening" || phase === "thinking")
            ask("cancel");
        rest();
    }
    function rest() {
        n += 1;
        [hide, confirm, settle].forEach(function(t) { t.stop(); });
        phase = "";
    }
    function say(ok, text, more) {
        good = ok;
        title = text;
        detail = more || "";
        phase = "answer";
        hide.interval = 4000;
        hide.restart();
    }

    function ask(op) { put(dir + "cmd", JSON.stringify({ n: n, op: op })); }
    function put(url, text) {
        var x = new XMLHttpRequest();
        x.open("PUT", url);
        x.send(text);
    }
    // `done` gets the file, or null, and only while the same phrase is on.
    function read(url, done) {
        var x = new XMLHttpRequest(), of = n;
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE || of !== voice.n || !voice.active)
                return;
            var v = null;
            try {
                v = JSON.parse(x.responseText);
            } catch (e) {}
            done(v);
        };
        x.open("GET", url);
        x.send();
    }

    property Timer hide: Timer { onTriggered: voice.rest() }
    property Timer poll: Timer {
        interval: 100
        repeat: true
        running: (voice.phase === "opening" || voice.phase === "listening" || voice.phase === "thinking") && !voice.quote
        onTriggered: voice.read(voice.dir + "state", voice.follow)
    }
    function follow(v) {
        if (quote || phase === "answer")
            return;
        var late = Date.now() - n;
        if (!v || v.n !== n) {
            if (late > 3000)
                say(false, "Голос не отвечает", "Он загружается пару минут после включения");
        } else if (v.state === "listening" || v.state === "thinking") {
            phase = v.state;
            if (late > 25000)
                stop();
        } else if (v.state === "nothing") {
            say(false, "Ничего не слышно", "Говорите сразу после «Слушаю»");
        } else if (v.state === "failed") {
            say(false, "Микрофон не отвечает");
        } else if (v.state === "heard") {
            var text = (v.text || "").replace(/[\s.!?…]+$/, "");
            quote = "«" + text + "»";
            if (!text)
                say(false, "Не расслышал");
            else if (!v.command)
                say(false, "Не понял", quote);
            else
                run(v.command);
        }
    }

    function run(c) {
        switch (c.op) {
        case "plug": return plug(c.on);
        case "alarm_set": return alarm(c.hour, c.minute, c.days || []);
        case "alarm_in":
            // Never early: the alarm rings as its minute begins.
            var at = new Date(Date.now() + c.minutes * 60000 + 59000);
            return alarm(at.getHours(), at.getMinutes(), []);
        case "alarm_off": return alarmOff();
        case "alarm_snooze":
            return say(false, alarmManager.delayedAlarms.length ? "Будильник уже отложен" : "Сейчас ничего не звонит", quote);
        case "music": return music(c.what);
        case "brightness": return brightness(c);
        case "ask": return answer(c.what);
        case "open":
            if (!uiPrefs.show(c.page + "View"))
                return say(false, "Такой страницы нет", quote);
            say(true, "Открываю", quote);
            hide.interval = 1200;
            hide.restart();
            return;
        }
        say(false, "Не понял", quote);
    }

    // Done when the plug itself says so.
    property var wanted: null
    property double wantedAt: 0
    function plug(on) {
        phase = "thinking";
        read(plugFile, function(v) {
            if (!v || !v.paired)
                return say(false, "Розетка не подключена", quote);
            if (!v.online)
                return say(false, "Розетка не в сети", quote);
            put("file:///run/open-cgs2/plug-cmd", on ? "on" : "off");
            wanted = on;
            wantedAt = Date.now();
            confirm.restart();
        });
    }
    property Timer confirm: Timer {
        interval: 250
        onTriggered: voice.read(voice.plugFile, function(v) {
            if (v && v.online && v.on === voice.wanted)
                voice.say(true, voice.wanted ? "Розетка включена" : "Розетка выключена", voice.quote);
            else if (Date.now() - voice.wantedAt > 6000)
                voice.say(false, "Розетка не ответила", voice.quote);
            else
                voice.confirm.restart();
        })
    }

    function untilAlarm(a) {
        var now = new Date(), best = Infinity;
        for (var d = 0; d < 8; d++) {
            var t = new Date(now.getFullYear(), now.getMonth(), now.getDate() + d, a.hour, a.minute);
            var day = t.getDay() === 0 ? 7 : t.getDay();
            if (t > now && (a.repeatDays.length === 0 || a.repeatDays.indexOf(day) >= 0))
                best = Math.min(best, t - now);
        }
        return best;
    }
    function when(a) {
        var days = a.repeatDays.slice().sort().join("");
        if (days)
            return days === "1234567" ? "каждый день" : days === "12345" ? "по будням" : days === "67" ? "по выходным"
                : a.repeatDays.slice().sort().map(function(d) { return ["", "пн", "вт", "ср", "чт", "пт", "сб", "вс"][d]; }).join(", ");
        return new Date(Date.now() + untilAlarm(a)).getDate() === new Date().getDate() ? "сегодня" : "завтра";
    }
    function alarm(hour, minute, days) {
        if (!alarmManager.loaded)
            return say(false, "Будильники ещё не загружены", quote);
        function same(a) { return a.hour === hour && a.minute === minute && a.repeatDays.slice().sort().join() === days.join(); }
        var old = alarmManager.alarms.find(same);
        if (old)
            alarmManager.setAlarmEnable(old.alarmId, true);
        else
            alarmManager.editAlarm(-1, hour * 10000 + minute * 100, days.join(","), ringtoneManager.defaultRingtoneKey, true);
        var a = alarmManager.alarms.find(same);
        say(true, "Будильник на " + a.displayTime + ", " + when(a), quote);
    }
    // The one that would ring next.
    function alarmOff() {
        if (alarmManager.delayedAlarms.length) {
            alarmManager.skipDelayedAlarm(alarmManager.delayedAlarms[0].alarmId);
            return say(true, "Отложенный будильник отменён", quote);
        }
        var next = alarmManager.alarms.filter(function(a) { return a.onoff; })
            .sort(function(a, b) { return untilAlarm(a) - untilAlarm(b); })[0];
        if (!next)
            return say(false, "Включённых будильников нет", quote);
        var text = "Выключен будильник " + next.displayTime + ", " + when(next);
        alarmManager.setAlarmEnable(next.alarmId, false);
        say(true, text, quote);
    }

    // Spotify's answer comes with the network's delay; what it refuses is in `notice`.
    property string asked: ""
    function music(what) {
        if (!spotify.config)
            return say(false, "Spotify не подключён", quote);
        phase = "thinking";
        asked = what;
        spotify.notice = "";
        spotify.control(what === "next" || what === "previous" ? "POST" : "PUT", what);
        settle.restart();
    }
    property Timer settle: Timer {
        interval: 1200
        onTriggered: {
            if (voice.phase !== "thinking")
                return;
            if (spotify.notice)
                voice.say(false, "Spotify не послушался", spotify.notice);
            else
                voice.say(true, { next: "Следующий трек", previous: "Предыдущий трек", pause: "Пауза", play: "Играю" }[voice.asked], voice.quote);
        }
    }

    // By hand from here on: a step is from the light there is now, which the room has set.
    function brightness(c) {
        if (c.auto) {
            screenManager.isAutoBrightness = true;
            return say(true, "Автояркость включена", quote);
        }
        function set(level) {
            screenManager.isAutoBrightness = false;
            screenManager.brightnessValue = Math.max(20, Math.min(1000, Math.round(level)));
            say(true, "Яркость " + Math.round(screenManager.brightnessValue / 10) + "%", quote);
        }
        if (c.percent !== undefined)
            return set(c.percent * 10);
        phase = "thinking";
        read(backlight, function(now) {
            if (typeof now !== "number" || now <= 0)
                now = screenManager.brightnessValue;
            set(c.step > 0 ? Math.max(now + 100, now * 1.5) : Math.min(now - 50, now / 1.5));
        });
    }

    function answer(what) {
        var a = airdataController;
        function reading(sensor, before, unit) {
            if (sensor.valid)
                say(true, before + sensor.valueString.replace(".", ",") + unit, quote);
            else
                say(false, "Датчик сейчас молчит", quote);
        }
        switch (what) {
        case "temperature": return reading(a.airTEMP, "Дома ", "°");
        case "humidity": return reading(a.airHUMI, "Влажность ", "%");
        case "co2": return reading(a.airCO2, "CO2 ", " ppm");
        case "pm25": return reading(a.airPM25, "PM2.5 ", " мкг/м³");
        case "noise": return reading(a.airNoise, "Шум ", " дБ");
        case "time": return say(true, "Сейчас " + Qt.formatTime(new Date(), "HH:mm"), quote);
        case "outside":
            var w = locationController.weatherData;
            return w.isValid ? say(true, "На улице " + w.temperature + "°", quote) : say(false, "Погоды пока нет", quote);
        case "air":
            if (!a.airCO2.valid)
                return say(false, "Датчик сейчас молчит", quote);
            var co2 = a.airCO2.rawValue;
            return say(true, co2 >= ventilation.limit ? "Пора проветрить" : co2 >= 800 ? "Воздух терпимый" : "Воздух свежий", "CO2 " + Math.round(co2) + " ppm");
        }
        say(false, "Не понял", quote);
    }
}
