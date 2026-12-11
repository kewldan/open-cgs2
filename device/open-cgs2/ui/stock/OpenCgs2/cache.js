// The last data each page fetched, kept in /userdata/open-cgs2/cache so a restarted screen shows
// it at once instead of waiting for the network. Saves are spaced out (`every` ms, 10 minutes by
// default) to spare the flash; the newest data is at most that old after a restart.
.pragma library

var dir = "file:///userdata/open-cgs2/cache/";
var saved = {};

function load(name, done) {
    var x = new XMLHttpRequest();
    x.onreadystatechange = function() {
        if (x.readyState !== XMLHttpRequest.DONE || !x.responseText)
            return;
        try {
            done(JSON.parse(x.responseText));
        } catch (e) {}
    };
    x.open("GET", dir + name + ".json");
    x.send();
}

function save(name, value, every) {
    var now = Date.now();
    if (saved[name] && now - saved[name] < (every === undefined ? 600000 : every))
        return;
    saved[name] = now;
    var x = new XMLHttpRequest();
    x.open("PUT", dir + name + ".json");
    x.send(JSON.stringify(value));
}
