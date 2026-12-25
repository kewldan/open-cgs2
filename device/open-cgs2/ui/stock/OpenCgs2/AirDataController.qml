import QtQml 2.14
import QtQml.Models 2.14
import Qing.Snow 1.0

// The stock airdataController: sensord's readings (/run/open-cgs2/sensors), or made-up ones off a
// device, as the stock app's sensors, with their history.
QtObject {
    id: controller
    readonly property string sensorsUrl: "file:///run/open-cgs2/sensors"
    property bool live: false
    // The battery as sensord reads it: percent (-1 before the first reading) and whether it charges.
    property int battery: -1
    property bool charging: false

    property Sensor airTEMP: Sensor {
        airType: Global.AIR_TEMP; name: "Temp"; unitString: "°C"
        decimals: 1; rawValue: 22.4; bounds: [17.9, 26.5]
        levelNames: ["Low", "Suitable", "High"]
        levelColors: ["#2d9bff", "#00d55b", "#ff8f2d"]
    }
    property Sensor airHUMI: Sensor {
        airType: Global.AIR_HUMI; name: "Humidity"; unitString: "%"
        rawValue: 41; bounds: [29.9, 60]
        levelNames: ["Dry", "Suitable", "Wet"]
        levelColors: ["#ff8f2d", "#00d55b", "#2d9bff"]
    }
    property Sensor airCO2: Sensor {
        airType: Global.AIR_CO2; name: "CO<sub>2</sub>"; unitString: "ppm"; rawValue: 612
        bounds: [1000, 2000, 3000, 5000]
        levelNames: ["Excellent", "Good", "Slightly polluted", "Moderately polluted", "Heavily polluted"]
    }
    property Sensor airTVOC: Sensor {
        airType: Global.AIR_TVOC; name: "eTVOC"; unitString: "index"; rawValue: 58
        bounds: [150, 250, 400]
        levelNames: ["Excellent", "Good", "Slightly high", "High"]
    }
    property Sensor airPM25: Sensor {
        airType: Global.AIR_PM25; name: "PM2.5"; unitString: "μg/m³"; rawValue: 6
        bounds: [35, 75, 115, 150]
        levelNames: ["Excellent", "Good", "Slightly polluted", "Moderately polluted", "Heavily polluted"]
    }
    property Sensor airPM10: Sensor {
        airType: Global.AIR_PM10; name: "PM10"; unitString: "μg/m³"; rawValue: 9
        bounds: [50, 150, 250, 350]
        levelNames: ["Excellent", "Good", "Slightly polluted", "Moderately polluted", "Heavily polluted"]
    }
    // Sound level from sensord's microphone sampler. The stock app has no levels for it; these are
    // the usual indoor bands (WHO: under 35-40 dB for rest, 55 dB annoys).
    property Sensor airNoise: Sensor {
        airType: Global.AIR_NOISE; name: "Noise"; unitString: "dB"
        bounds: [40, 55, 70]
        levelNames: ["Quiet", "Moderate", "Noisy", "Very noisy"]
    }
    // The CGS2 has neither a barometer nor a PMV estimate: the stock app leaves these null, which
    // hides the second reading on the main card.
    property Sensor airPOA: null
    property Sensor airPMV: null
    property Sensor airAQI: Sensor { name: "AQI"; unitString: "" }

    property bool isAutoCalibCO2Enabled: true
    property bool isTVOCWarning: false
    property int pmSensorAutoOffTimer: 0
    property var dailyHistoryList: []
    property real maxHourlyHistory: 0
    property real minHourlyHostory: 0
    // The stock hourly chart's C++ model, with the roles its delegate reads.
    property ListModel hourlyModel: ListModel {}

    signal getHistoryFinished()
    signal errorOccured(int error)

    function closeTVOCWarning() { isTVOCWarning = false; }
    function restoreCO2() {}
    function restoreTVOC() {}

    // sensord's hourly summaries: a CSV per UTC year of each hour's mean, min and max.
    property string hourlyDir: "file:///userdata/open-cgs2/hourly/"
    readonly property int hourlyHours: 24
    readonly property int dailyDays: 30

    function sensorOf(type) {
        switch (type) {
        case Global.AIR_TEMP: return [airTEMP, "temp"];
        case Global.AIR_HUMI: return [airHUMI, "humidity"];
        case Global.AIR_CO2: return [airCO2, "co2"];
        case Global.AIR_TVOC: return [airTVOC, "voc"];
        case Global.AIR_PM25: return [airPM25, "pm25"];
        case Global.AIR_PM10: return [airPM10, "pm10"];
        }
        return [null, ""];
    }

    function readText(url, done) {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState === XMLHttpRequest.DONE)
                done(x.status === 200 || x.status === 0 ? x.responseText : "");
        };
        x.open("GET", url);
        x.send();
    }

    // Rows of {time, mean, min, max} for one column, from the year files the last month spans.
    function readHourly(column, done) {
        var now = new Date();
        var years = [now.getUTCFullYear()];
        var first = new Date(now.getTime() - dailyDays * 86400000).getUTCFullYear();
        if (first !== years[0])
            years.unshift(first);
        var texts = [];
        (function next(i) {
            if (i === years.length) {
                var rows = [];
                texts.forEach(function(text) {
                    var lines = text.split("\n");
                    if (lines.length < 2)
                        return;
                    var head = lines[0].split(",");
                    var c = head.indexOf(column);
                    if (c < 0)
                        return;
                    for (var l = 1; l < lines.length; l++) {
                        var f = lines[l].split(",");
                        if (f.length <= c + 2 || f[c] === "")
                            continue;
                        rows.push({ time: Number(f[0]), mean: Number(f[c]), min: Number(f[c + 1]),
                                    max: Number(f[c + 2]) });
                    }
                });
                done(rows);
                return;
            }
            readText(hourlyDir + years[i] + ".csv", function(t) { texts.push(t); next(i + 1); });
        })(0);
    }

    function pad(n) { return (n < 10 ? "0" : "") + n; }

    function getAirHistoryList(type) {
        var so = sensorOf(type), sensor = so[0];
        if (!sensor) {
            errorOccured(AirError.GetHistoryError);
            return;
        }
        readHourly(so[1], function(rows) {
            var byHour = {};
            rows.forEach(function(r) { byHour[r.time] = r; });
            var hour = Math.floor(Date.now() / 3600000) * 3600;
            hourlyModel.clear();
            var lo = Infinity, hi = -Infinity;
            // Newest first: the stock charts run right to left from index 0.
            for (var t = hour - 3600; t >= hour - hourlyHours * 3600; t -= 3600) {
                var r = byHour[t], d = new Date(t * 1000), ok = r !== undefined;
                if (ok) {
                    lo = Math.min(lo, r.mean);
                    hi = Math.max(hi, r.mean);
                }
                hourlyModel.append({
                    modelValue: ok ? sensor.format(r.mean) : "99999",
                    modelValueColor: ok ? String(sensor.colorFor(r.mean)) : "#ffffff",
                    modelTime: pad(d.getHours()) + ":00",
                    modelDatetime: pad(d.getMonth() + 1) + "/" + pad(d.getDate()) + " " + pad(d.getHours()) + ":00",
                    modelUnit: sensor.unitString,
                    modelIsShowTime: d.getHours() % 6 === 0
                });
            }
            minHourlyHostory = lo === Infinity ? 0 : lo;
            maxHourlyHistory = hi === -Infinity ? 0 : hi;

            var days = {}, order = [];
            rows.forEach(function(r) {
                var d = new Date(r.time * 1000);
                var key = d.getFullYear() * 10000 + (d.getMonth() + 1) * 100 + d.getDate();
                if (!days[key]) {
                    days[key] = { min: r.min, max: r.max, date: d };
                    order.push(key);
                } else {
                    days[key].min = Math.min(days[key].min, r.min);
                    days[key].max = Math.max(days[key].max, r.max);
                }
            });
            dailyHistoryList = order.slice(-dailyDays).reverse().map(function(k) {
                var x = days[k];
                return { minValue: sensor.format(x.min), maxValue: sensor.format(x.max),
                         minValueColor: String(sensor.colorFor(x.min)),
                         maxValueColor: String(sensor.colorFor(x.max)),
                         dateString: pad(x.date.getMonth() + 1) + "/" + pad(x.date.getDate()),
                         unitString: sensor.unitString };
            });
            getHistoryFinished();
        });
    }

    function update(r) {
        airTEMP.rawValue = r.temperature;
        airHUMI.rawValue = r.humidity;
        airCO2.rawValue = r.co2;
        airTVOC.rawValue = r.tvoc;
        airTVOC.initializing = r.tvoc === null;
        airPM25.rawValue = r.pm25;
        airPM10.rawValue = r.pm10;
        airNoise.rawValue = r.noise;
        if (typeof r.battery === "number")
            battery = r.battery;
        charging = r.charging === true;
    }

    property Timer poll: Timer {
        // In the dark only the CO2 alert reads them.
        interval: screenManager.isScreenOn ? 2000 : 10000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            if (uiPrefs.swiping)
                return;
            var x = new XMLHttpRequest();
            x.onreadystatechange = function() {
                if (x.readyState !== XMLHttpRequest.DONE)
                    return;
                try {
                    controller.update(JSON.parse(x.responseText));
                    controller.live = true;
                } catch (e) {
                    controller.live = false;
                }
            };
            x.open("GET", controller.sensorsUrl);
            x.send();
        }
    }
}
