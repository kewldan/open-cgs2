import QtQml 2.14

// What panel tells the screen (panel/src/link/ui.rs), from /run/open-cgs2/ui-sync: the documents
// that have changed and what to do now. Numbers are times in ms, so what is older than this screen
// has been read by it at its start.
QtObject {
    id: link
    property double seen: Date.now()

    property bool screenOn: true

    signal changed(string name)
    signal command(var cmd)

    property Timer poll: Timer {
        interval: 1000
        running: true
        repeat: true
        onTriggered: {
            if (uiPrefs.swiping)
                return;
            var x = new XMLHttpRequest();
            x.onreadystatechange = function() {
                if (x.readyState !== XMLHttpRequest.DONE || !x.responseText)
                    return;
                var v = null;
                try {
                    v = JSON.parse(x.responseText);
                } catch (e) {
                    return;
                }
                link.screenOn = v.screen !== false;
                var from = link.seen, last = from, docs = v.docs || {};
                Object.keys(docs).forEach(function(name) { last = Math.max(last, docs[name]); });
                (v.cmds || []).forEach(function(c) { last = Math.max(last, c.n); });
                link.seen = last;
                Object.keys(docs).forEach(function(name) {
                    if (docs[name] > from)
                        link.changed(name);
                });
                (v.cmds || []).forEach(function(c) {
                    if (c.n > from)
                        link.command(c);
                });
            };
            x.open("GET", "file:///run/open-cgs2/ui-sync");
            x.send();
        }
    }
}
