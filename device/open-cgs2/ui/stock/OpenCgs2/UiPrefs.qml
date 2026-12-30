import QtQuick 2.14
import Qt.labs.settings 1.0

// How the screen looks, from ui.json: the clock, the battery's number, our pages and their order,
// and what the island shows. The stock settings change the first two.
QtObject {
    id: prefs
    property bool clock24: true
    property bool batteryPercentage: true
    // The ids of our pages on show, none until ui.json has been looked for.
    property var pages: []
    property var island: ({ update: true, alarm: true, music: true, co2: true })

    // Whether the main pages are being swiped (the stock MainPage.qml, patched by stockui). Every
    // millisecond of the GUI thread then comes out of a frame, so polls skip their turn, and
    // answers from the network wait in `whenStill` until the pages rest.
    property bool swiping: false
    // Runs while the pages are swiped and moves a dot in Root.qml, so that every refresh of the
    // screen has something to draw. When the GUI thread comes round before the next touch report,
    // nothing has changed, and Qt then sleeps through a whole refresh: under a finger frames took
    // 25 ms instead of 17 (measured on the device).
    property real pace: 0
    property NumberAnimation pacing: NumberAnimation {
        target: prefs
        property: "pace"
        from: 0
        to: 1
        duration: 1000
        loops: Animation.Infinite
        running: prefs.swiping
    }
    property var waiting: []
    function whenStill(f) {
        if (swiping)
            waiting.push(f);
        else
            f();
    }
    onSwipingChanged: {
        if (swiping)
            return;
        var fs = waiting;
        waiting = [];
        fs.forEach(function(f) { f(); });
    }

    readonly property var sources: ({
        crypto: Qt.resolvedUrl("Pages/CryptoView.qml"),
        rates: Qt.resolvedUrl("Pages/RatesView.qml"),
        github: Qt.resolvedUrl("Pages/GithubView.qml"),
        omniflow: Qt.resolvedUrl("Pages/OmniflowView.qml"),
        spotify: Qt.resolvedUrl("Pages/SpotifyView.qml"),
        plug: Qt.resolvedUrl("Pages/PlugView.qml")
    })

    function indexOf(model, name) {
        for (var i = 0; i < model.count; i++)
            if (model.get(i).name === name)
                return i;
        return -1;
    }

    property var mainModel: null
    property var mainView: null
    // Turns to a main page by its name in the model; false when it is not among them.
    function show(name) {
        var i = mainModel ? indexOf(mainModel, name) : -1;
        if (i >= 0)
            mainView.currentIndex = i;
        return i >= 0;
    }

    // Brings the main pages' model (the stock MainPage.qml, patched by stockui) to `pages`, after
    // the stock pages and before the settings, and leaves the page on show where it is.
    function arrange(model, view) {
        mainModel = model;
        mainView = view;
        var shown = view.currentIndex >= 0 && view.currentIndex < model.count ? model.get(view.currentIndex).name : "";
        var names = pages.map(function(id) { return id + "View"; });
        Object.keys(sources).forEach(function(id) {
            var i = indexOf(model, id + "View");
            if (i >= 0 && pages.indexOf(id) < 0)
                model.remove(i);
        });
        var at = Math.max(indexOf(model, "airDatasView"), indexOf(model, "summaryView")) + 1;
        pages.forEach(function(id, i) {
            var from = indexOf(model, names[i]);
            if (from < 0)
                model.insert(at + i, { name: names[i], source: String(sources[id]) });
            else if (from !== at + i)
                model.move(from, at + i, 1);
        });
        var now = indexOf(model, shown);
        view.currentIndex = now >= 0 ? now : 0;
    }

    onClock24Changed: doc.put({ clock24: clock24 })
    onBatteryPercentageChanged: doc.put({ battery_percentage: batteryPercentage })

    property Doc doc: Doc {
        name: "ui"
        onReady: {
            if (missing) {
                prefs.pages = Object.keys(prefs.sources);
                prefs.batteryPercentage = old.batteryPercentage;
                put({ battery_percentage: prefs.batteryPercentage });
                return;
            }
            var v = value, flags = v.island || {};
            prefs.clock24 = v.clock24 !== false;
            prefs.batteryPercentage = v.battery_percentage !== false;
            var on = Array.isArray(v.pages)
                ? v.pages.filter(function(p) { return p.on !== false && prefs.sources[p.id] !== undefined; }).map(function(p) { return p.id; })
                : Object.keys(prefs.sources);
            if (on.join() !== prefs.pages.join())
                prefs.pages = on;
            prefs.island = { update: flags.update !== false, alarm: flags.alarm !== false, music: flags.music !== false, co2: flags.co2 !== false };
        }
    }
    // Where the battery's number was kept before ui.json.
    property Settings old: Settings {
        fileName: "/userdata/open-cgs2/screen-prefs.ini"
        property bool batteryPercentage: true
    }
}
