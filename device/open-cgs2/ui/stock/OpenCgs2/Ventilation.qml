import QtQuick 2.14

// "Open a window": when CO2 rises past `limit` ppm the stock over-limit page says so, with a chime,
// and again every `repeatMinutes` while it stays high; it is ready again once CO2 falls below
// `rearm`. Quiet at night (00:00–08:00), when the screen is off.
Item {
    id: vent
    property var sensor
    property RingtoneManager ringtones
    property int limit: 1000
    property int rearm: 850
    property int repeatMinutes: 45
    property bool armed: true
    property double lastAlert: 0
    readonly property string name: "Open a window"

    function check() {
        var v = sensor ? sensor.rawValue : null;
        if (v === null || v === undefined || isNaN(v))
            return;
        if (v < rearm) {
            armed = true;
            return;
        }
        var now = new Date();
        if (v < limit || now.getHours() < 8)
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
        onRawValueChanged: vent.check()
    }
}
