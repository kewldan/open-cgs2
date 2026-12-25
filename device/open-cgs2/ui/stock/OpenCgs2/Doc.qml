import QtQml 2.14

// A settings' document, /userdata/open-cgs2/NAME.json, which panel keeps the same as the control
// panel's (panel/src/link): read at the start and again when Link says it has changed.
QtObject {
    id: doc
    property string name
    property var value: ({})
    // The file has been looked for; `missing` when there was none.
    property bool loaded: false
    property bool missing: false
    readonly property string file: "file:///userdata/open-cgs2/" + name + ".json"

    // `value` is fresh.
    signal ready()

    function load() {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            var v = null;
            try {
                v = JSON.parse(x.responseText);
            } catch (e) {}
            missing = !v || typeof v !== "object";
            if (!missing)
                value = v;
            loaded = true;
            ready();
        };
        x.open("GET", file);
        x.send();
    }

    // With the keys in order, so that equal documents are equal texts.
    function text(v) {
        if (Array.isArray(v))
            return "[" + v.map(text).join(",") + "]";
        if (v !== null && typeof v === "object")
            return "{" + Object.keys(v).sort().map(function(k) { return JSON.stringify(k) + ":" + text(v[k]); }).join(",") + "}";
        return JSON.stringify(v);
    }

    // Changes keys made on the screen; the rest of the file stays. Nothing is written when nothing
    // changes, nor before the file has been read.
    function put(changes) {
        if (!loaded)
            return;
        var next = Object.assign({}, value, changes);
        if (!missing && text(next) === text(value))
            return;
        missing = false;
        value = next;
        var x = new XMLHttpRequest();
        x.open("PUT", file);
        x.send(JSON.stringify(next));
    }

    Component.onCompleted: load()
}
