import QtQuick 2.14

// The stock alarmManager: alarms kept in /userdata/open-cgs2/alarms.json, rung through the stock
// alarm page (global.triggerAlarm) and `ringtones`. A ringing alarm lights a dark screen: it asks
// panel to by creating /run/open-cgs2/wake. "Later" rings again after `snoozeMinutes`; an alarm
// without repeat days turns itself off once rung.
Item {
    id: manager
    property RingtoneManager ringtones
    readonly property string file: "file:///userdata/open-cgs2/alarms.json"
    readonly property int snoozeMinutes: ringtones ? ringtones.snoozeMinutes : 9

    // {alarmId, hour, minute, displayTime, repeatDays: [1 Monday … 7 Sunday], onoff, delay, ringtoneKey}
    property var alarms: []
    readonly property int alarmCount: alarms.length
    readonly property bool hasAlarms: alarms.some(function(a) { return a.onoff; })
    // Snoozed alarms: {alarmId, at (ms), triggeredTimes, downcount}.
    property var delayedAlarms: []
    property int ringing: 0
    property bool loaded: false
    // The last command from a phone carried out.
    property double lastCommand: 0

    signal alarmsStatusChanged(bool triggering)

    function pad(n) { return (n < 10 ? "0" : "") + n; }

    function displayRepeatText(days) {
        days = (days || []).map(Number).filter(function(d) { return d >= 1 && d <= 7; });
        if (days.length === 0)
            return qsTr("Once");
        if (days.length === 7)
            return qsTr("Every day");
        var s = days.slice().sort().join(",");
        if (s === "1,2,3,4,5")
            return qsTr("Weekdays");
        if (s === "6,7")
            return qsTr("Weekends");
        var names = ["", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        return days.slice().sort().map(function(d) { return names[d]; }).join(", ");
    }

    function save(done) {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState === XMLHttpRequest.DONE && done)
                done();
        };
        x.open("PUT", file);
        x.send(JSON.stringify(alarms));
    }
    function loadAlarms() {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            try {
                var v = JSON.parse(x.responseText);
                if (Array.isArray(v))
                    alarms = v;
            } catch (e) {}
            loaded = true;
        };
        x.open("GET", file);
        x.send();
    }

    function make(id, hour, minute, days, key, delay, onoff) {
        return { alarmId: id, hour: hour, minute: minute, displayTime: pad(hour) + ":" + pad(minute),
                 repeatDays: days, onoff: onoff, delay: delay, ringtoneKey: key };
    }

    // From the stock edit page: `hhmmss` as a number (73000 for 07:30), `days` as "1,2,3".
    function editAlarm(id, hhmmss, days, key, delay) {
        var hour = Math.floor(hhmmss / 10000), minute = Math.floor(hhmmss / 100) % 100;
        var list = days === "" ? [] : String(days).split(",").map(Number);
        var next = alarms.slice(), i = next.findIndex(function(a) { return a.alarmId === id; });
        if (i >= 0) {
            next[i] = make(id, hour, minute, list, key, delay, true);
        } else {
            var top = 0;
            next.forEach(function(a) { top = Math.max(top, a.alarmId); });
            next.push(make(top + 1, hour, minute, list, key, delay, true));
        }
        next.sort(function(a, b) { return a.hour * 60 + a.minute - b.hour * 60 - b.minute; });
        alarms = next;
        save();
    }
    function removeAlarm(id) {
        alarms = alarms.filter(function(a) { return a.alarmId !== id; });
        skipDelayedAlarm(id);
        save();
    }
    function setAlarmEnable(id, on) {
        alarms = alarms.map(function(a) { return a.alarmId === id ? Object.assign({}, a, { onoff: on }) : a; });
        save();
    }

    // The control panel's list in place of ours, already checked by panel.
    function replaceAlarms(list) {
        alarms = list.map(function(a) {
            return make(a.alarmId, a.hour, a.minute, a.repeatDays, a.ringtoneKey || ringtones.defaultRingtoneKey, a.delay, a.onoff);
        });
        delayedAlarms = delayedAlarms.filter(function(d) { return alarms.some(function(a) { return a.alarmId === d.alarmId && a.onoff; }); });
        save();
    }

    // Changes from the phone's page and the control panel (panel/src/web_alarms.rs), which has checked them: a list of commands
    // numbered `n`, each carried out once and answered with its number and the alarms after it.
    function runCommands(list) {
        var news = list.filter(function(c) { return c.n > lastCommand; });
        if (news.length === 0)
            return;
        news.forEach(function(c) {
            if (c.op === "save")
                editAlarm(c.id, c.hour * 10000 + c.minute * 100, c.repeatDays.join(","), c.ringtoneKey || ringtones.defaultRingtoneKey, c.delay);
            else if (c.op === "enable")
                setAlarmEnable(c.id, c.on);
            else if (c.op === "remove")
                removeAlarm(c.id);
            else if (c.op === "replace")
                replaceAlarms(c.alarms);
            lastCommand = c.n;
        });
        save(function() {
            var x = new XMLHttpRequest();
            x.open("PUT", "file:///run/open-cgs2/alarm-ack");
            x.send(JSON.stringify({ n: lastCommand, alarms: alarms }));
        });
    }
    Timer {
        interval: 1000
        running: manager.loaded
        repeat: true
        onTriggered: {
            var x = new XMLHttpRequest();
            x.onreadystatechange = function() {
                if (x.readyState !== XMLHttpRequest.DONE || x.responseText.length < 3)
                    return;
                var list = [];
                try {
                    list = JSON.parse(x.responseText);
                } catch (e) {}
                manager.runCommands(list);
            };
            x.open("GET", "file:///run/open-cgs2/alarm-cmd");
            x.send();
        }
    }

    function wakeScreen() {
        var x = new XMLHttpRequest();
        x.open("PUT", "file:///run/open-cgs2/wake");
        x.send("alarm");
    }

    function triggerAlarmId(id, times) {
        var a = alarms.find(function(x) { return x.alarmId === id; });
        if (!a)
            return;
        wakeScreen();
        ringing = id;
        ringtones.playAlarmRintone(a.ringtoneKey, true);
        alarmsStatusChanged(true);
        global.triggerAlarm(a, times);
    }
    // "Later" on the alarm page.
    function delayAlarm(id, times) {
        ringtones.stopPlay();
        ringing = 0;
        var d = delayedAlarms.filter(function(x) { return x.alarmId !== id; });
        d.push({ alarmId: id, at: Date.now() + snoozeMinutes * 60000, triggeredTimes: times, downcount: snoozeMinutes + " min" });
        delayedAlarms = d;
        alarmsStatusChanged(false);
    }
    function stopAlarm(id) {
        ringtones.stopPlay();
        ringing = 0;
        skipDelayedAlarm(id);
        alarmsStatusChanged(false);
    }
    function skipDelayedAlarm(id) {
        delayedAlarms = delayedAlarms.filter(function(x) { return x.alarmId !== id; });
    }

    // What the updater (update.sh) waits for, in /run/open-cgs2/busy: an alarm that rings, sleeps
    // or is due within three minutes, which a restart of the screen would lose.
    Timer {
        interval: 20000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            var now = new Date(), m = now.getHours() * 60 + now.getMinutes();
            var soon = manager.alarms.some(function(a) {
                return a.onoff && (a.hour * 60 + a.minute - m + 1440) % 1440 <= 3;
            });
            var x = new XMLHttpRequest();
            x.open("PUT", "file:///run/open-cgs2/busy");
            x.send(manager.ringing !== 0 || manager.delayedAlarms.length > 0 || soon ? "alarm" : "");
        }
    }

    Timer {
        interval: 1000
        running: true
        repeat: true
        // Not the minute it starts in, so a restart does not ring an alarm twice.
        property int lastMinute: new Date().getHours() * 60 + new Date().getMinutes()
        onTriggered: {
            var now = new Date(), minute = now.getHours() * 60 + now.getMinutes();
            // Snoozes counting down, and those due.
            if (manager.delayedAlarms.length > 0) {
                var due = [], left = [];
                manager.delayedAlarms.forEach(function(d) {
                    if (d.at <= now.getTime())
                        due.push(d);
                    else
                        left.push(Object.assign({}, d, { downcount: Math.ceil((d.at - now.getTime()) / 60000) + " min" }));
                });
                manager.delayedAlarms = left;
                due.forEach(function(d) { manager.triggerAlarmId(d.alarmId, d.triggeredTimes); });
            }
            if (minute === lastMinute)
                return;
            lastMinute = minute;
            var day = now.getDay() === 0 ? 7 : now.getDay(), once = [];
            manager.alarms.forEach(function(a) {
                if (!a.onoff || a.hour * 60 + a.minute !== minute)
                    return;
                if (a.repeatDays.length > 0 && a.repeatDays.indexOf(day) < 0)
                    return;
                if (a.repeatDays.length === 0)
                    once.push(a.alarmId);
                manager.triggerAlarmId(a.alarmId, 0);
            });
            once.forEach(function(id) { manager.setAlarmEnable(id, false); });
        }
    }

    Component.onCompleted: loadAlarms()
}
