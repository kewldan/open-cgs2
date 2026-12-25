import QtQuick 2.14

// "Open a window": when CO2 rises past `limit` ppm the stock over-limit page says so, with a chime,
// and again every `repeatMinutes` while it stays high; it is ready again once CO2 falls below
// `rearm`. Not in the quiet hours (00:00–08:00 unless ventilation.json says otherwise).
Item {
    id: vent
    property var sensor
    property RingtoneManager ringtones
    readonly property bool on: prefs.value.on !== false
    readonly property int limit: prefs.value.limit || 1000
    readonly property int rearm: prefs.value.rearm === undefined ? Math.min(850, limit - 1) : prefs.value.rearm
    readonly property int repeatMinutes: prefs.value.repeat_minutes || 45
    property Doc prefs: Doc { name: "ventilation" }
    property bool armed: true
    property double lastAlert: 0
    readonly property string name: "Open a window"

    function minutes(time, other) {
        var m = /^(\d+):(\d+)$/.exec(time || "");
        return m ? Number(m[1]) * 60 + Number(m[2]) : other;
    }
    function quiet(now) {
        var q = prefs.value.quiet || {}, from = minutes(q.from, 0), to = minutes(q.to, 480);
        var m = now.getHours() * 60 + now.getMinutes();
        return from <= to ? m >= from && m < to : m >= from || m < to;
    }

    function check() {
        var v = sensor ? sensor.rawValue : null;
        if (v === null || v === undefined || isNaN(v))
            return;
        if (v < rearm) {
            armed = true;
            return;
        }
        var now = new Date();
        if (!on || !prefs.loaded || v < limit || quiet(now))
            return;
        if (!armed && now.getTime() - lastAlert < repeatMinutes * 60000)
            return;
        armed = false;
        lastAlert = now.getTime();
        ringtones.playOverlimitVolumeSound();
        global.triggerOverLimit({ id: 1, name: name, valueStr: String(limit), triggerValueStr: String(Math.round(v)),
                                  sOperator: ">", triggerColor: "#ffc22d" });
    }

    Connections {
        target: vent.sensor
        function onRawValueChanged() { vent.check(); }
    }
}
