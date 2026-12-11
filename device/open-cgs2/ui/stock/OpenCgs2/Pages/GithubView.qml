import QtQuick 2.14
import Qing.Controls 1.0
import "../cache.js" as Cache

// GitHub at a glance: the last 15 weeks of contributions as the profile's squares, the latest CI
// run of the repositories pushed to last, and stars and followers. Settings in
// /userdata/open-cgs2/github.json: {"user": "kewldan", "token": "…", "repos": ["omniflow"]}; with
// a token (read-only, no scopes needed for public data) the squares count everything the profile
// does and refreshes come every 2 minutes, without one only public events every 10.
Item {
    id: page
    implicitWidth: 720
    implicitHeight: 720

    property string user: "kewldan"
    property string token: ""
    property var pinned: []
    property var profile: null
    property int stars: 0
    // Contributions per day, oldest first, 105 days ending today.
    property var days: []
    // {repo, workflow, branch, state: success|failure|running|none, ago}
    property var runs: []
    property bool live: false

    readonly property int weeks: 15
    readonly property var greens: ["#1d2a22", "#0e4429", "#006d32", "#26a641", "#39d353"]

    function restore() {}

    function remember() {
        if (live)
            Cache.save("github", { profile: profile, stars: stars, days: days, runs: runs }, 120000);
    }
    onDaysChanged: remember()
    onRunsChanged: remember()

    function get(url, done) {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            var v = null;
            if (x.status === 200 || (x.status === 0 && x.responseText !== "")) {
                try {
                    v = JSON.parse(x.responseText);
                } catch (e) {}
            }
            done(v);
        };
        x.open(url.indexOf("graphql") > 0 ? "POST" : "GET", url);
        if (url.indexOf("https://api.github.com") === 0) {
            x.setRequestHeader("Accept", "application/vnd.github+json");
            if (token)
                x.setRequestHeader("Authorization", "Bearer " + token);
        }
        return x;
    }
    function call(url, done, body) { get(url, done).send(body || null); }

    function ago(iso) {
        var m = Math.round((Date.now() - new Date(iso).getTime()) / 60000);
        if (m < 60) return m + " min";
        if (m < 48 * 60) return Math.round(m / 60) + " h";
        return Math.round(m / 1440) + " d";
    }
    function dayKey(d) { return d.getFullYear() * 10000 + (d.getMonth() + 1) * 100 + d.getDate(); }

    function refresh() {
        call("https://api.github.com/users/" + user, function(v) {
            if (v && v.login) {
                profile = v;
                live = true;
            }
        });
        call("https://api.github.com/users/" + user + "/repos?per_page=100&sort=pushed", function(v) {
            if (!v || !v.length)
                return;
            var s = 0;
            v.forEach(function(r) { s += r.stargazers_count; });
            stars = s;
            var names = pinned.length > 0 ? pinned : v.filter(function(r) { return !r.fork; }).slice(0, 3).map(function(r) { return r.name; });
            loadRuns(names.slice(0, 3));
        });
        if (token)
            call("https://api.github.com/graphql", function(v) {
                try {
                    var out = [];
                    v.data.user.contributionsCollection.contributionCalendar.weeks.forEach(function(w) {
                        w.contributionDays.forEach(function(d) { out.push(d.contributionCount); });
                    });
                    days = out.slice(-weeks * 7);
                } catch (e) {}
            }, JSON.stringify({ query: "{ user(login: \"" + user + "\") { contributionsCollection { contributionCalendar { weeks { contributionDays { contributionCount } } } } } }" }));
        else
            call("https://api.github.com/users/" + user + "/events/public?per_page=100", function(v) {
                if (!v || !v.length)
                    return;
                var count = {};
                v.forEach(function(e) {
                    var k = dayKey(new Date(e.created_at));
                    count[k] = (count[k] || 0) + (e.type === "PushEvent" ? Math.max(1, e.payload.size || 1) : 1);
                });
                var out = [], today = new Date();
                for (var i = weeks * 7 - 1; i >= 0; i--)
                    out.push(count[dayKey(new Date(today.getTime() - i * 86400000))] || 0);
                days = out;
            });
    }

    function loadRuns(names) {
        var got = names.map(function(n) { return { repo: n, workflow: "", branch: "", state: "none", ago: "" }; });
        names.forEach(function(n, i) {
            call("https://api.github.com/repos/" + user + "/" + n + "/actions/runs?per_page=1", function(v) {
                if (v && v.workflow_runs && v.workflow_runs.length > 0) {
                    var r = v.workflow_runs[0];
                    got[i] = { repo: n, workflow: r.name, branch: r.head_branch,
                               state: r.status !== "completed" ? "running" : r.conclusion === "success" ? "success" : "failure",
                               ago: ago(r.updated_at) };
                }
                runs = got.slice();
            });
        });
    }

    function stateColor(s) {
        return s === "success" ? "#00d55b" : s === "failure" ? "#ff4b4b" : s === "running" ? "#ffc22d" : "#666666";
    }
    function level(n, top) {
        if (n <= 0) return 0;
        return Math.min(4, 1 + Math.floor(3 * n / Math.max(1, top)));
    }

    // Who: name and the numbers.
    QText {
        x: 30
        y: 100
        font.pixelSize: 40
        font.weight: Font.Medium
        text: page.profile ? (page.profile.name || page.profile.login) : page.user
    }
    QText {
        x: 30
        y: 152
        font.pixelSize: 26
        opacity: 0.5
        text: page.profile ? "★ " + page.stars + "   " + page.profile.followers + " followers   " + page.profile.public_repos + " repos"
                           : (page.live ? "" : "Waiting for network...")
    }

    // The squares: weeks left to right, Monday at the top.
    Item {
        id: grid
        x: 30
        y: 205
        width: 660
        height: 7 * 30 - 6
        readonly property int busiest: Math.max.apply(null, page.days.concat([1]))
        // Squares up to today's, today being in the last column at its weekday.
        readonly property int shown: {
            var d = new Date().getDay();
            return page.weeks * 7 - (6 - (d === 0 ? 6 : d - 1));
        }
        Repeater {
            model: page.weeks * 7
            delegate: Rectangle {
                readonly property int at: page.days.length - grid.shown + index
                readonly property int n: at >= 0 && at < page.days.length ? page.days[at] : -1
                x: Math.floor(index / 7) * 44
                y: (index % 7) * 30
                width: 38
                height: 24
                radius: 6
                visible: index < grid.shown
                color: n < 0 ? "#141414" : page.greens[page.level(n, grid.busiest)]
                Behavior on color { ColorAnimation { duration: 400 } }
            }
        }
    }

    // CI: the newest run of each repository.
    Column {
        x: 30
        y: 440
        spacing: 14
        Repeater {
            model: page.runs
            delegate: Item {
                width: 660
                height: 72
                Rectangle {
                    anchors.fill: parent
                    radius: 20
                    color: page.stateColor(modelData.state)
                    opacity: 0.14
                }
                Rectangle {
                    x: 20
                    y: 21
                    width: 30
                    height: 30
                    radius: 15
                    color: page.stateColor(modelData.state)
                    SequentialAnimation on opacity {
                        running: modelData.state === "running" && page.visible
                        loops: Animation.Infinite
                        NumberAnimation { to: 0.3; duration: 700; easing.type: Easing.InOutQuad }
                        NumberAnimation { to: 1; duration: 700; easing.type: Easing.InOutQuad }
                    }
                }
                QText {
                    x: 70
                    y: 8
                    font.pixelSize: 28
                    font.weight: Font.Medium
                    text: modelData.repo
                }
                QText {
                    x: 70
                    y: 40
                    width: 440
                    font.pixelSize: 22
                    opacity: 0.5
                    text: modelData.workflow ? modelData.workflow + " · " + modelData.branch : "No CI runs"
                }
                QText {
                    anchors.right: parent.right
                    anchors.rightMargin: 24
                    anchors.verticalCenter: parent.verticalCenter
                    font.pixelSize: 24
                    opacity: 0.6
                    text: modelData.ago
                }
            }
        }
    }

    Timer {
        interval: page.token ? 120000 : 600000
        running: true
        repeat: true
        onTriggered: page.refresh()
    }

    Component.onCompleted: {
        Cache.load("github", function(v) {
            if (page.live)
                return;
            page.profile = v.profile;
            page.stars = v.stars || 0;
            page.days = v.days || [];
            page.runs = v.runs || [];
        });
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            try {
                var v = JSON.parse(x.responseText);
                user = v.user || user;
                token = v.token || "";
                pinned = v.repos || [];
            } catch (e) {}
            page.refresh();
        };
        x.open("GET", "file:///userdata/open-cgs2/github.json");
        x.send();
    }
}
