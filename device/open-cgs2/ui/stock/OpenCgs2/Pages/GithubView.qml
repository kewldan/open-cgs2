import QtQuick 2.14
import Qing.Controls 1.0
import ".."
import "../cache.js" as Cache

// GitHub at a glance: today's contributions and the streak, 22 weeks of them as the profile's
// squares, and the latest commits with how their checks went. Settings in
// /userdata/open-cgs2/github.json: {"user": "kewldan", "token": "…", "repos": ["omniflow"]}. With a
// token (read-only) one GraphQL request brings all of it, private work included, every 2 minutes;
// without one only what is public, every 10. Nothing is asked while the page or the screen is off.
Item {
    id: page
    implicitWidth: 720
    implicitHeight: 720

    property string user: "kewldan"
    property string token: ""
    property var pinned: []
    property string name: ""
    // Contributions in the last year; -1 without a token, which it takes.
    property int total: -1
    // Contributions per day, oldest first, ending today.
    property var days: []
    // {repo, message, at (ms), state: success|failure|running|none}, newest first.
    property var commits: []
    property bool live: false
    property bool configured: false
    property double asked: 0
    property double now: Date.now()

    readonly property int weeks: 22
    readonly property int today: days.length > 0 ? days[days.length - 1] : 0
    // Days in a row with contributions; today may still be without.
    readonly property int streak: {
        var n = 0;
        for (var i = days.length - 1; i >= 0; i--) {
            if (days[i] > 0)
                n++;
            else if (i < days.length - 1)
                break;
        }
        return n;
    }
    // Where each shade begins, by quarters of the days that have any: one busy day does not leave
    // all the others dark.
    readonly property var steps: {
        var some = days.filter(function(n) { return n > 0; }).sort(function(a, b) { return a - b; });
        return [0.25, 0.5, 0.75].map(function(q) { return some.length ? some[Math.floor(q * (some.length - 1))] : 1; });
    }
    readonly property var shades: ["#1b1d1f", "#0c4a29", "#0a7a3e", "#05b152", "#4dff96"]

    function restore() {}

    function shade(n) {
        if (n <= 0)
            return shades[0];
        return shades[1 + (n > steps[0] ? 1 : 0) + (n > steps[1] ? 1 : 0) + (n > steps[2] ? 1 : 0)];
    }
    function stateColor(s) {
        return s === "success" ? "#00d55b" : s === "failure" ? "#ff4b4b" : s === "running" ? "#ffc22d" : "#5a5e62";
    }
    function stateOf(rollup) {
        var s = rollup ? rollup.state : "";
        return s === "SUCCESS" ? "success" : s === "FAILURE" || s === "ERROR" ? "failure" : s ? "running" : "none";
    }
    function ago(at) {
        var m = Math.max(0, Math.round((now - at) / 60000));
        return m < 1 ? "now" : m < 60 ? m + " min" : m < 48 * 60 ? Math.round(m / 60) + " h" : Math.round(m / 1440) + " d";
    }
    function group(n) {
        var s = String(n), out = "";
        while (s.length > 3) {
            out = "," + s.slice(-3) + out;
            s = s.slice(0, -3);
        }
        return s + out;
    }
    function dayKey(d) { return d.getFullYear() * 10000 + (d.getMonth() + 1) * 100 + d.getDate(); }

    function request(url, body, done) {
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
        x.open(body ? "POST" : "GET", url);
        if (url.indexOf("https://api.github.com") === 0) {
            x.setRequestHeader("Accept", "application/vnd.github+json");
            if (token)
                x.setRequestHeader("Authorization", "Bearer " + token);
        }
        x.send(body || null);
    }

    function refresh() {
        asked = Date.now();
        now = asked;
        if (token)
            askAll(user);
        else
            askPublic(user);
    }

    function askAll(who) {
        var heads = "{ name refs(refPrefix: \"refs/heads/\", first: 20) { nodes { target { ... on Commit { oid "
            + "statusCheckRollup { state } history(first: 3) { nodes { oid messageHeadline committedDate } } } } } } }";
        var repos = pinned.length > 0
            ? pinned.map(function(r, i) { return "r" + i + ": repository(owner: $u, name: " + JSON.stringify(r) + ") " + heads; }).join(" ")
            : "";
        var query = "query($u: String!) { user(login: $u) { login name contributionsCollection { contributionCalendar { "
            + "totalContributions weeks { contributionDays { contributionCount } } } } "
            + (repos ? "" : "repositories(first: 4, ownerAffiliations: OWNER, isFork: false, orderBy: {field: PUSHED_AT, direction: DESC}) { nodes " + heads + " }")
            + " } " + repos + " }";
        request("https://api.github.com/graphql", JSON.stringify({ query: query, variables: { u: who } }), function(v) {
            // Another user or a page without a token by now.
            if (who !== user || !v || !v.data || !v.data.user)
                return;
            var u = v.data.user, calendar = u.contributionsCollection.contributionCalendar, out = [];
            calendar.weeks.forEach(function(w) {
                w.contributionDays.forEach(function(d) { out.push(d.contributionCount); });
            });
            var list = u.repositories ? u.repositories.nodes : pinned.map(function(r, i) { return v.data["r" + i]; });
            var seen = {}, states = {}, all = [];
            list.forEach(function(r) {
                if (!r || !r.refs)
                    return;
                r.refs.nodes.forEach(function(b) {
                    var head = b.target;
                    if (!head || !head.history)
                        return;
                    states[head.oid] = stateOf(head.statusCheckRollup);
                    head.history.nodes.forEach(function(c) {
                        if (!seen[c.oid])
                            all.push(seen[c.oid] = { oid: c.oid, repo: r.name, message: c.messageHeadline, at: new Date(c.committedDate).getTime() });
                    });
                });
            });
            show(u.name || u.login, calendar.totalContributions, out, all.map(function(c) {
                return { repo: c.repo, message: c.message, at: c.at, state: states[c.oid] || "none" };
            }));
        });
    }

    function askPublic(who) {
        request("https://api.github.com/users/" + who + "/events/public?per_page=100", null, function(v) {
            if (who !== user || !v || !v.length)
                return;
            var count = {}, repos = [];
            v.forEach(function(e) {
                var k = dayKey(new Date(e.created_at));
                count[k] = (count[k] || 0) + 1;
                var name = e.repo.name;
                if (e.type === "PushEvent" && name.split("/")[0].toLowerCase() === who.toLowerCase() && repos.indexOf(name) < 0)
                    repos.push(name);
            });
            var out = [], day = new Date();
            for (var i = weeks * 7 - 1; i >= 0; i--)
                out.push(count[dayKey(new Date(day.getTime() - i * 86400000))] || 0);
            show(who, -1, out, commits);
            if (pinned.length > 0)
                repos = pinned.map(function(r) { return who + "/" + r; });
            var all = [];
            repos.slice(0, 3).forEach(function(repo) {
                request("https://api.github.com/repos/" + repo + "/commits?per_page=3", null, function(list) {
                    if (who !== user || !list || !list.length)
                        return;
                    list.forEach(function(c) {
                        all.push({ repo: repo.split("/")[1], message: c.commit.message.split("\n")[0],
                                   at: new Date(c.commit.committer.date).getTime(), state: "none" });
                    });
                    show(who, -1, out, all);
                });
            });
        });
    }

    function show(who, sum, list, news) {
        live = true;
        name = who;
        total = sum;
        list = list.slice(-weeks * 7);
        news = news.slice().sort(function(a, b) { return b.at - a.at; }).slice(0, 3);
        // Only what differs: each of these makes its delegates again.
        if (JSON.stringify(list) !== JSON.stringify(days))
            days = list;
        if (JSON.stringify(news) !== JSON.stringify(commits))
            commits = news;
        Cache.save("github", { user: user, name: name, total: total, days: days, commits: commits });
    }

    // Today, and the streak.
    QNumber {
        id: count
        property real shown: page.today
        Behavior on shown { NumberAnimation { duration: 700; easing.type: Easing.OutCubic } }
        x: 30
        y: 82
        height: 130
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 130
        text: Math.round(shown)
    }
    QText {
        anchors.left: count.right
        anchors.leftMargin: 18
        y: 112
        font.pixelSize: 30
        font.weight: Font.Medium
        text: "today"
    }
    QText {
        anchors.left: count.right
        anchors.leftMargin: 18
        y: 152
        width: 300
        font.pixelSize: 24
        opacity: 0.5
        text: !page.live && page.days.length === 0 ? "Waiting for network..."
            : page.total >= 0 ? page.group(page.total) + " this year" : "public only"
    }
    Rectangle {
        anchors.right: parent.right
        anchors.rightMargin: 30
        y: 118
        width: streakText.implicitWidth + 44
        height: 60
        radius: 30
        visible: page.streak > 1
        color: "#123322"
        QText {
            id: streakText
            anchors.centerIn: parent
            font.pixelSize: 26
            font.weight: Font.Medium
            color: "#4dff96"
            text: page.streak + " days in a row"
        }
    }

    // The squares: weeks left to right, Monday at the top, today's ringed.
    Item {
        id: grid
        x: 30
        y: 258
        width: 660
        height: 7 * cell - gap
        readonly property int cell: 30
        readonly property int gap: 5
        readonly property date date: new Date(page.now)
        // Squares up to today's, today being in the last column at its weekday.
        readonly property int shown: page.weeks * 7 - 6 + (date.getDay() + 6) % 7

        // A month's name over the first week that begins in it.
        Repeater {
            model: page.weeks
            delegate: QText {
                readonly property date monday: new Date(grid.date.getFullYear(), grid.date.getMonth(), grid.date.getDate() - (grid.shown - 1 - index * 7))
                x: index * grid.cell
                y: -32
                font.pixelSize: 20
                opacity: 0.4
                visible: monday.getDate() <= 7 && index < page.weeks - 1
                text: visible ? ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][monday.getMonth()] : ""
            }
        }
        Repeater {
            model: grid.shown
            delegate: Rectangle {
                readonly property int at: page.days.length - grid.shown + index
                x: Math.floor(index / 7) * grid.cell
                y: (index % 7) * grid.cell
                width: grid.cell - grid.gap
                height: width
                radius: 6
                color: page.shade(at >= 0 && at < page.days.length ? page.days[at] : 0)
                border.width: index === grid.shown - 1 ? 2 : 0
                border.color: "#ffffff"
            }
        }
    }

    // The latest commits.
    Rectangle {
        x: 30
        y: 486
        width: 660
        height: 210
        radius: 20
        color: "#17191b"
        visible: page.commits.length > 0
        Repeater {
            model: page.commits
            delegate: Item {
                y: index * 70
                width: 660
                height: 70
                Rectangle {
                    x: 58
                    width: 582
                    height: 1
                    color: "#2a2d30"
                    visible: index > 0
                }
                Rectangle {
                    x: 24
                    anchors.verticalCenter: parent.verticalCenter
                    width: 16
                    height: 16
                    radius: 8
                    color: page.stateColor(modelData.state)
                    SequentialAnimation on opacity {
                        running: modelData.state === "running" && page.seen
                        loops: Animation.Infinite
                        NumberAnimation { to: 0.3; duration: 700; easing.type: Easing.InOutQuad }
                        NumberAnimation { to: 1; duration: 700; easing.type: Easing.InOutQuad }
                    }
                }
                QText {
                    x: 58
                    y: 7
                    width: 582
                    font.pixelSize: 25
                    textFormat: Text.PlainText
                    text: modelData.message
                }
                QText {
                    x: 58
                    y: 38
                    width: 440
                    font.pixelSize: 20
                    opacity: 0.5
                    textFormat: Text.PlainText
                    text: modelData.repo
                }
                QText {
                    anchors.right: parent.right
                    anchors.rightMargin: 20
                    y: 38
                    font.pixelSize: 20
                    opacity: 0.5
                    text: page.ago(modelData.at)
                }
            }
        }
    }

    // Seen: asks at once when the last answer is old, then keeps up.
    property Settled settled: Settled { shown: page.visible }
    readonly property bool seen: configured && settled.on && screenManager.isScreenOn
    readonly property int every: token ? 120000 : 600000
    onSeenChanged: {
        if (!seen)
            return;
        now = Date.now();
        if (now - asked >= every)
            refresh();
    }
    Timer {
        interval: 30000
        running: page.seen
        repeat: true
        onTriggered: {
            page.now = Date.now();
            if (page.now - page.asked >= page.every)
                page.refresh();
        }
    }

    Component.onCompleted: load()

    function load() {
        request("file:///userdata/open-cgs2/github.json", null, function(v) {
            v = v || {};
            var who = v.user || "kewldan";
            if (who !== user) {
                live = false;
                days = [];
                commits = [];
                total = -1;
            }
            user = who;
            token = v.token || "";
            pinned = v.repos || [];
            asked = 0;
            Cache.load("github", function(c) {
                if (page.live || !c || c.user !== page.user)
                    return;
                page.name = c.name || "";
                page.total = c.total === undefined ? -1 : c.total;
                page.days = c.days || [];
                page.commits = c.commits || [];
            });
            if (configured && seen)
                refresh();
            configured = true;
        });
    }
    Connections {
        target: link
        function onChanged(name) {
            if (name === "github")
                page.load();
        }
    }
}
