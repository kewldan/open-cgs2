import QtQml 2.14
import "cache.js" as Cache
import Qing.Snow 1.0

// The stock locationController: the city, its weather now, 24 hours and 7 days ahead, and its air.
// Like Breezy Weather, several sources are combined rather than one trusted: four models from
// Open-Meteo (ECMWF IFS, DWD ICON, NOAA GFS, MET Nordic) and wttr.in, each temperature the
// median of the sources that have it and each sky the one most of them agree on. The air comes
// from Open-Meteo's CAMS forecast (US AQI, the scale the stock pages colour). Refreshed every 15
// minutes; /userdata/open-cgs2/location.json ({"city", "latitude", "longitude"}) moves it.
QtObject {
    id: location
    property string cityName: "Saint Petersburg"
    property string autoCityName: cityName
    property bool isAutoCity: false
    property real latitude: 59.9386
    property real longitude: 30.3141
    readonly property var models: ["ecmwf_ifs025", "icon_seamless", "gfs_seamless", "metno_seamless"]
    // How many sources gave the latest forecast, for whoever wants to say so.
    property int sourceCount: 0

    property QtObject weatherData: QtObject {
        property bool isValid: false
        property string temperature: "--"
        property string minimumTemperature: "--"
        property string maximumTemperature: "--"
        property string skycon: "CLEAR_DAY"
        property string aqi: "--"
        property color aqiColor: "#ffffff"
        property color temperatureColor: "#ffffff"
        property string uv: "--"
        property color uvColor: "#ffffff"
        property string noDriving: "None"
        property bool hasDriving: false
    }
    property var weatherFHList: []
    property var weatherFDList: []
    property var aqiFHList: []
    property var aqiFDList: []

    signal getWeatherForecastFinished()
    signal getAQIForecastFinished()
    signal errorOccured(int error)

    function selectCity(city) {}
    function fuzzySearchCity(text) { return []; }

    function getWeatherForecast() {
        if (weatherFDList.length > 0)
            Qt.callLater(getWeatherForecastFinished);
        else
            refresh(function(ok) {
                if (ok)
                    getWeatherForecastFinished();
                else
                    errorOccured(LocationError.GetWeatherForecastError);
            });
    }
    function getAQIForecast() {
        if (aqiFDList.length > 0)
            Qt.callLater(getAQIForecastFinished);
        else
            refresh(function(ok) {
                if (ok && aqiFDList.length > 0)
                    getAQIForecastFinished();
                else
                    errorOccured(LocationError.GetAQIForecastError);
            });
    }

    function get(url, done) {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            uiPrefs.whenStill(function() {
                var v = null;
                if (x.status === 200 || (x.status === 0 && x.responseText !== "")) {
                    try {
                        v = JSON.parse(x.responseText);
                    } catch (e) {}
                }
                done(v);
            });
        };
        x.open("GET", url);
        x.send();
    }

    function median(a) {
        a = a.filter(function(v) { return v !== null && v !== undefined && !isNaN(v); }).sort(function(x, y) { return x - y; });
        if (a.length === 0)
            return NaN;
        var m = Math.floor(a.length / 2);
        return a.length % 2 ? a[m] : (a[m - 1] + a[m]) / 2;
    }
    // The value most of `a` agree on, the first on a tie.
    function consensus(a) {
        var n = {}, best = null;
        a.forEach(function(v) {
            if (v === null || v === undefined)
                return;
            n[v] = (n[v] || 0) + 1;
            if (best === null || n[v] > n[best])
                best = v;
        });
        return best;
    }
    function deg(v) { return isNaN(v) ? "--" : String(Math.round(v)); }
    function pad(n) { return (n < 10 ? "0" : "") + n; }

    // A WMO weather code as the stock icons name it.
    function skycon(code, day) {
        if (code === null || code === undefined)
            return day ? "CLEAR_DAY" : "CLEAR_NIGHT";
        if (code <= 1)
            return day ? "CLEAR_DAY" : "CLEAR_NIGHT";
        if (code === 2)
            return day ? "PARTLY_CLOUDY_DAY" : "PARTLY_CLOUDY_NIGHT";
        if (code === 3)
            return "CLOUDY";
        if (code === 45 || code === 48)
            return "FOG";
        if (code === 56 || code === 57 || code === 66 || code === 67)
            return "SLEET";
        if ((code >= 71 && code <= 77) || code === 85 || code === 86)
            return "SNOW";
        return "RAIN";
    }
    // wttr.in's WorldWeatherOnline codes, roughly as WMO's.
    function wwoToWmo(c) {
        c = Number(c);
        if (c === 113) return 0;
        if (c === 116) return 2;
        if (c === 119 || c === 122) return 3;
        if (c === 143 || c === 248 || c === 260) return 45;
        if ([179, 227, 230, 323, 326, 329, 332, 335, 338, 368, 371, 392, 395].indexOf(c) >= 0) return 73;
        if ([182, 185, 281, 284, 311, 314, 317, 320, 350, 362, 365, 374, 377].indexOf(c) >= 0) return 66;
        return 61;
    }

    function aqiColor(v) {
        if (isNaN(v)) return "#ffffff";
        if (v <= 50) return "#00d55b";
        if (v <= 100) return "#ffc22d";
        if (v <= 150) return "#ff8f2d";
        if (v <= 200) return "#ff4b4b";
        if (v <= 300) return "#b44bff";
        return "#9b1c3a";
    }
    function uvColor(v) {
        if (isNaN(v)) return "#ffffff";
        if (v < 3) return "#00d55b";
        if (v < 6) return "#ffc22d";
        if (v < 8) return "#ff8f2d";
        if (v < 11) return "#ff4b4b";
        return "#b44bff";
    }
    function temperatureColor(v) {
        if (isNaN(v)) return "#ffffff";
        if (v <= -10) return "#7a9bff";
        if (v <= 0) return "#2ec5ff";
        if (v <= 15) return "#3ee07b";
        if (v <= 25) return "#ffc22d";
        return "#ff6a3d";
    }

    property bool busy: false
    // Whether the forecast came from the network since the start, not only from the cache.
    property bool fresh: false
    property int rounds: 0
    property Timer deadline: Timer {
        property var finish: null
        interval: 20000
        onTriggered: finish()
    }
    property var waiting: []

    // Fetches every source, then merges them; `done(ok)` once the forecast is in or failed.
    function refresh(done) {
        if (done)
            waiting.push(done);
        if (busy)
            return;
        busy = true;
        var got = { meteo: null, wttr: null, air: null }, left = 3, round = ++rounds;
        // A source that has not answered by the deadline is left out of this round.
        function finish() {
            if (round !== rounds || --left > 0)
                return;
            rounds++;
            deadline.stop();
            busy = false;
            var ok = merge(got.meteo, got.wttr, got.air);
            if (ok) {
                fresh = true;
                Cache.save("weather", Object.assign({ place: place() }, got), 0);
            }
            var w = waiting;
            waiting = [];
            w.forEach(function(f) { f(ok); });
        }
        deadline.finish = function() {
            left = 1;
            finish();
        };
        deadline.restart();
        var at = "latitude=" + latitude + "&longitude=" + longitude + "&timezone=auto";
        get("https://api.open-meteo.com/v1/forecast?" + at + "&models=" + models.join(",")
            + "&current=temperature_2m,weather_code,is_day"
            + "&hourly=temperature_2m,weather_code,is_day&forecast_hours=25"
            + "&daily=weather_code,temperature_2m_max,temperature_2m_min,uv_index_max&forecast_days=7",
            function(v) { got.meteo = v; finish(); });
        get("https://wttr.in/" + latitude + "," + longitude + "?format=j1", function(v) { got.wttr = v; finish(); });
        get("https://air-quality-api.open-meteo.com/v1/air-quality?" + at
            + "&current=us_aqi,uv_index&hourly=us_aqi&forecast_days=5",
            function(v) { got.air = v; finish(); });
    }

    // The models' values of `name` in Open-Meteo's `block` at `i`.
    function modelValues(block, name, i) {
        var out = [];
        models.forEach(function(m) {
            var s = block[name + "_" + m];
            if (s !== undefined)
                out.push(i === undefined ? s : s[i]);
        });
        if (block[name] !== undefined)
            out.push(i === undefined ? block[name] : block[name][i]);
        return out;
    }

    function merge(meteo, wttr, air) {
        // Without Open-Meteo the last forecast stays.
        if (!meteo || !meteo.daily)
            return false;
        var sources = models.filter(function(m) { return meteo.daily["temperature_2m_max_" + m] !== undefined; }).length;
        var w = wttr && wttr.current_condition ? wttr : null;
        sourceCount = sources + (w ? 1 : 0);

        // Now.
        var c = meteo.current, day = c.is_day === 1 || modelValues(c, "is_day").indexOf(1) >= 0;
        var temps = modelValues(c, "temperature_2m"), codes = modelValues(c, "weather_code");
        if (w) {
            temps.push(Number(w.current_condition[0].temp_C));
            codes.push(wwoToWmo(w.current_condition[0].weatherCode));
        }
        var now = median(temps);
        weatherData.temperature = deg(now);
        weatherData.temperatureColor = temperatureColor(now);
        weatherData.skycon = skycon(consensus(codes), day);

        // The next 24 hours.
        var h = meteo.hourly, hours = [];
        for (var i = 0; i < h.time.length && hours.length < 24; i++) {
            var t = new Date(h.time[i]);
            if (t.getTime() + 3600000 <= Date.now())
                continue;
            var ht = modelValues(h, "temperature_2m", i), hc = modelValues(h, "weather_code", i);
            var hd = modelValues(h, "is_day", i).indexOf(1) >= 0;
            hours.push({ temperature: deg(median(ht)), skycon: skycon(consensus(hc), hd),
                         timeString: pad(t.getHours()) + ":00" });
        }
        weatherFHList = hours;

        // The next 7 days, wttr.in joining for the days it has.
        var d = meteo.daily, days = [];
        for (var j = 0; j < d.time.length; j++) {
            var hi = modelValues(d, "temperature_2m_max", j), lo = modelValues(d, "temperature_2m_min", j);
            var dc = modelValues(d, "weather_code", j);
            if (w && w.weather) {
                w.weather.forEach(function(x) {
                    if (x.date === d.time[j]) {
                        hi.push(Number(x.maxtempC));
                        lo.push(Number(x.mintempC));
                    }
                });
            }
            var max = median(hi), min = median(lo), date = new Date(d.time[j] + "T12:00:00"), code = consensus(dc);
            days.push({ maximumTemperature: deg(max), minimumTemperature: deg(min),
                        maximumTemperatureColor: temperatureColor(max), minimumTemperatureColor: temperatureColor(min),
                        daySkycon: skycon(code, true), nightSkycon: skycon(code, false),
                        dateString: pad(date.getMonth() + 1) + "/" + pad(date.getDate()) });
            if (j === 0) {
                weatherData.maximumTemperature = deg(max);
                weatherData.minimumTemperature = deg(min);
            }
        }
        weatherFDList = days;

        // The air.
        var uv = air && air.current ? air.current.uv_index : median(modelValues(d, "uv_index_max", 0));
        weatherData.uv = isNaN(uv) || uv === null ? "--" : String(Math.round(uv));
        weatherData.uvColor = uvColor(uv);
        if (air && air.current && air.hourly) {
            var a = air.current.us_aqi;
            weatherData.aqi = a === null ? "--" : String(Math.round(a));
            weatherData.aqiColor = aqiColor(a);
            var ah = [], ad = {}, order = [];
            for (var k = 0; k < air.hourly.time.length; k++) {
                var at = new Date(air.hourly.time[k]), v = air.hourly.us_aqi[k];
                if (v === null)
                    continue;
                if (at.getTime() + 3600000 > Date.now() && ah.length < 24)
                    ah.push({ value: String(Math.round(v)), valueColor: aqiColor(v), timeString: pad(at.getHours()) + ":00" });
                var key = air.hourly.time[k].substring(0, 10);
                if (!ad[key]) {
                    ad[key] = { min: v, max: v, date: at };
                    order.push(key);
                }
                ad[key].min = Math.min(ad[key].min, v);
                ad[key].max = Math.max(ad[key].max, v);
            }
            aqiFHList = ah;
            aqiFDList = order.map(function(key) {
                var x = ad[key];
                return { minValue: String(Math.round(x.min)), maxValue: String(Math.round(x.max)),
                         minValueColor: aqiColor(x.min), maxValueColor: aqiColor(x.max),
                         dateString: pad(x.date.getMonth() + 1) + "/" + pad(x.date.getDate()) };
            });
        }
        weatherData.isValid = true;
        return true;
    }

    // Every 15 minutes, or every 30 s until the first fresh forecast is in: the screen starts before the
    // network does.
    property Timer timer: Timer {
        interval: location.fresh ? 15 * 60 * 1000 : 30 * 1000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: location.refresh(null)
    }

    Component.onCompleted: {
        loadLocation();
    }

    function place() { return latitude + "," + longitude; }
    property bool placed: false

    function loadLocation() { get("file:///userdata/open-cgs2/location.json", function(v) {
        var before = place();
        if (v && v.latitude !== undefined) {
            cityName = v.city || cityName;
            latitude = v.latitude;
            longitude = v.longitude;
        }
        if (!placed) {
            placed = true;
            // The last forecast, if it was for here, until a fresh one comes.
            Cache.load("weather", function(c) {
                if (!location.fresh && c && (!c.place || c.place === place()))
                    merge(c.meteo, c.wttr, c.air);
            });
        }
        if (place() !== before) {
            // The round under way asks about the last place.
            rounds++;
            busy = false;
            fresh = false;
            weatherData.isValid = false;
            refresh(null);
        }
    }) }
}
