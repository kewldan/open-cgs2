import QtQml 2.14

// Voice commands: asks `voice` (voice/src/main.rs) for a phrase, follows it and does what it asks
// for. The island shows it: `phase` is "" at rest, then "opening", "listening", "thinking" and
// "answer" with `title` and `detail`. The phrases are Russian, and so are the answers. What cannot
// be seen to have happened is also said aloud (Speech.qml): answers, alarms and what went wrong.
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
        speech.hush();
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
        speech.hush();
    }
    // `aloud` is how it is said; what went wrong is said as it is written.
    function say(ok, text, more, aloud) {
        good = ok;
        title = text;
        detail = more || "";
        phase = "answer";
        hide.interval = 4000;
        hide.restart();
        speech.say(aloud === undefined ? (ok ? "" : text) : aloud);
    }
    // It stays until the end is heard.
    function spoken(seconds) {
        if (phase !== "answer")
            return;
        hide.interval = Math.max(3500, seconds * 1000 + 1000);
        hide.restart();
    }
    // For the control panel: how loud the voice is.
    function sample() {
        if (!active)
            speech.say("Вот так звучит мой голос.");
    }

    function ask(op) { put(dir + "cmd", JSON.stringify({ n: n, op: op, aloud: speech.level() > 0 })); }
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
                say(false, "Голос не отвечает", "Он загружается пару минут после включения", "");
        } else if (v.state === "listening" || v.state === "thinking") {
            phase = v.state;
            if (late > 25000)
                stop();
        } else if (v.state === "nothing") {
            say(false, "Ничего не слышно", "Говорите сразу после «Слушаю»", "");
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
        case "speech": return tune(c.to);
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
    function when(a, aloud) {
        var days = a.repeatDays.slice().sort().join("");
        if (days) {
            var names = days.split("").map(function(d) {
                return (aloud ? ["", "понедельникам", "вторникам", "средам", "четвергам", "пятницам", "субботам", "воскресеньям"]
                    : ["", "пн", "вт", "ср", "чт", "пт", "сб", "вс"])[d];
            });
            return days === "1234567" ? "каждый день" : days === "12345" ? "по будням" : days === "67" ? "по выходным"
                : !aloud ? names.join(", ") : "по " + names.join(", ").replace(/, ([^,]*)$/, " и $1");
        }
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
        say(true, "Будильник на " + a.displayTime + ", " + when(a), quote, "Будильник на " + speech.time(hour, minute) + ", " + when(a, true));
    }
    // The one that would ring next.
    function alarmOff() {
        if (alarmManager.delayedAlarms.length) {
            alarmManager.skipDelayedAlarm(alarmManager.delayedAlarms[0].alarmId);
            return say(true, "Отложенный будильник отменён", quote, "Отложенный будильник отменён");
        }
        var next = alarmManager.alarms.filter(function(a) { return a.onoff; })
            .sort(function(a, b) { return untilAlarm(a) - untilAlarm(b); })[0];
        if (!next)
            return say(false, "Включённых будильников нет", quote);
        var text = "Выключен будильник " + next.displayTime + ", " + when(next);
        var aloud = "Выключен будильник на " + speech.time(next.hour, next.minute) + ", " + when(next, true);
        alarmManager.setAlarmEnable(next.alarmId, false);
        say(true, text, quote, aloud);
    }

    // Spotify's answer comes with the network's delay; what it refuses is in `notice`.
    property string asked: ""
    function music(what) {
        if (!spotify.config)
            return say(false, "Spotify не подключён", quote, "Спотифай не подключён");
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
                voice.say(false, "Spotify не послушался", spotify.notice, "Спотифай не послушался");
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

    // How loud the answers are, by night the night's.
    function tune(to) {
        var r = ringtoneManager, night = ventilation.quiet(new Date());
        function set(key, level) {
            var v = {};
            v[key] = level;
            r.prefs.put(v);
            r.prefs.ready();
        }
        if (to === "off") {
            set("voice", 0);
            return say(true, "Отвечаю молча", quote);
        }
        if (r.voiceVolume === 0)
            set("voice", 60);
        if (night && r.voiceNightVolume === 0)
            set("voice_night", 20);
        if (to === "on")
            return say(true, "Отвечаю вслух", quote, "Отвечаю вслух");
        var now = speech.level(), next = Math.max(10, Math.min(100, now + (to === "louder" ? 20 : -20)));
        set(night ? "voice_night" : "voice", next);
        say(true, "Громкость голоса " + next + "%", quote, next === now ? (to === "louder" ? "Громче не могу" : "Тише не могу") : "Теперь так");
    }

    function answer(what) {
        var a = airdataController;
        function reading(sensor, before, unit, said, one, few, many) {
            if (sensor.valid)
                say(true, before + sensor.valueString.replace(".", ",") + unit, quote,
                    said + (one ? speech.amount(Number(sensor.valueString), one, few, many) : speech.number(Number(sensor.valueString))));
            else
                say(false, "Датчик сейчас молчит", quote);
        }
        switch (what) {
        case "temperature": return reading(a.airTEMP, "Дома ", "°", "Дома ", "градус", "градуса", "градусов");
        case "humidity": return reading(a.airHUMI, "Влажность ", "%", "Влажность ", "процент", "процента", "процентов");
        case "co2": return reading(a.airCO2, "CO2 ", " ppm", "Углекислый газ ");
        case "pm25": return reading(a.airPM25, "PM2.5 ", " мкг/м³", "Пыль ", "микрограмм", "микрограмма", "микрограммов");
        case "noise": return reading(a.airNoise, "Шум ", " дБ", "Шум ", "децибел", "децибела", "децибел");
        case "time":
            var t = new Date();
            return say(true, "Сейчас " + Qt.formatTime(t, "HH:mm"), quote, "Сейчас " + speech.time(t.getHours(), t.getMinutes()));
        case "outside":
            var w = locationController.weatherData;
            return w.isValid ? say(true, "На улице " + w.temperature + "°", quote, "На улице " + speech.amount(Number(w.temperature), "градус", "градуса", "градусов")) : say(false, "Погоды пока нет", quote);
        case "air":
            if (!a.airCO2.valid)
                return say(false, "Датчик сейчас молчит", quote);
            var co2 = a.airCO2.rawValue;
            var air = co2 >= ventilation.limit ? "Пора проветрить" : co2 >= 800 ? "Воздух терпимый" : "Воздух свежий";
            return say(true, air, "CO2 " + Math.round(co2) + " ppm", air + ". Углекислый газ " + Math.round(co2));
        }
        say(false, "Не понял", quote);
    }
}
