import QtQuick 2.14
import Qing.Controls 1.0
import ".."
import "../cache.js" as Cache

// Omniflow: whether it is up and each dependency with it, who is online on the VPN now, and the
// money and orders of the dashboard's window. The answers come from panel's fetcher
// (/run/open-cgs2/fetch), set up in /userdata/open-cgs2/fetch.json under these names:
//   omniflow_ready      GET https://HOST/readyz (public), or /healthz where only that is exposed
//                       (up or down and the version, without the dependencies)
//   omniflow_health     GET https://HOST/v1/admin/overview/health, "Authorization": "Bearer oft_…"
//                       (the dependencies; a named token with system.read only)
//   remnawave           GET https://PANEL/api/system/stats, "Authorization": "Bearer API_TOKEN"
//   omniflow_dashboard  GET https://HOST/v1/admin/overview/dashboard, the same token
Item {
    id: page
    implicitWidth: 720
    implicitHeight: 720

    property var ready: null
    property var health: null
    property var stats: null
    property var dashboard: null

    function restore() {}

    function read(name, done) {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            try {
                done(JSON.parse(x.responseText));
            } catch (e) {
                done(null);
            }
        };
        x.open("GET", "file:///run/open-cgs2/fetch/" + name + ".json");
        x.send();
    }
    // Fresh answers replace the cached ones; a missing file (panel has not fetched since the
    // restart) keeps what was there.
    function refresh() {
        read("omniflow_ready", function(v) { if (v) ready = v; remember(); });
        read("omniflow_health", function(v) { if (v && v.dependencies) health = v; });
        read("remnawave", function(v) { if (v) stats = v; });
        read("omniflow_dashboard", function(v) { if (v) dashboard = v; });
    }
    function remember() {
        if (ready || stats || dashboard)
            Cache.save("omniflow", { ready: ready, health: health, stats: stats, dashboard: dashboard }, 300000);
    }
    Component.onCompleted: Cache.load("omniflow", function(v) {
        ready = ready || v.ready;
        health = health || v.health;
        stats = stats || v.stats;
        dashboard = dashboard || v.dashboard;
    })

    // The dependencies: from the token's health answer, else from /readyz where it is public.
    readonly property var checks: health ? health.dependencies : ready && ready.checks ? ready.checks : null
    readonly property string state: health ? (health.healthy ? "up" : "degraded")
        : !ready ? "unknown" : ready.status === "ready" || ready.status === "ok" ? "up" : "degraded"
    readonly property color stateColor: state === "up" ? "#00d55b" : state === "degraded" ? "#ff4b4b" : "#888888"
    readonly property var online: {
        var r = stats && stats.response ? stats.response : stats;
        if (!r)
            return null;
        if (r.onlineStats && r.onlineStats.onlineNow !== undefined)
            return r.onlineStats.onlineNow;
        if (r.users && r.users.onlineNow !== undefined)
            return r.users.onlineNow;
        return r.onlineNow !== undefined ? r.onlineNow : null;
    }
    readonly property var nodesOnline: {
        var r = stats && stats.response ? stats.response : stats;
        return r && r.nodes && r.nodes.totalOnline !== undefined ? r.nodes.totalOnline : null;
    }
    readonly property string window: {
        if (!dashboard || !dashboard.windowSeconds)
            return "";
        var h = dashboard.windowSeconds / 3600;
        return h <= 24 ? h + " h" : Math.round(h / 24) + " days";
    }
    readonly property var revenue: dashboard && dashboard.revenue && dashboard.revenue.length > 0 ? dashboard.revenue[0] : null
    readonly property var orderCount: {
        if (!dashboard || !dashboard.revenue)
            return null;
        var n = 0;
        dashboard.revenue.forEach(function(r) { n += r.orderCount; });
        return n;
    }
    readonly property var paymentSeries: {
        var p = dashboard && dashboard.payments ? dashboard.payments : [];
        for (var i = 0; i < p.length; i++)
            if (p[i].series && p[i].series.length > 1)
                return p[i].series;
        return [];
    }

    function group(v) {
        var whole = Math.round(v).toString(), out = "";
        while (whole.length > 3) {
            out = "," + whole.slice(-3) + out;
            whole = whole.slice(0, -3);
        }
        return whole + out;
    }

    // Up or not, with each dependency.
    Item {
        x: 30
        y: 100
        width: 660
        height: 150
        Rectangle {
            anchors.fill: parent
            radius: 20
            color: page.stateColor
            opacity: 0.14
            Behavior on color { ColorAnimation { duration: 400 } }
        }
        Rectangle {
            id: beacon
            x: 24
            anchors.verticalCenter: title.verticalCenter
            width: 26
            height: 26
            radius: 13
            color: page.stateColor
            SequentialAnimation on scale {
                running: page.state !== "up" && page.settled.on
                loops: Animation.Infinite
                NumberAnimation { to: 1.35; duration: 600; easing.type: Easing.OutQuad }
                NumberAnimation { to: 1; duration: 600; easing.type: Easing.InQuad }
            }
        }
        QText {
            id: title
            x: 66
            y: 14
            font.pixelSize: 36
            font.weight: Font.Medium
            text: "Omniflow"
        }
        QText {
            anchors.right: parent.right
            anchors.rightMargin: 24
            anchors.baseline: title.baseline
            font.pixelSize: 28
            color: page.stateColor
            text: page.state === "up" ? "Up" : page.state === "degraded" ? "Degraded" : "No data"
        }
        // Where only /healthz is reachable there are no checks to list: what it says instead.
        QText {
            x: 24
            y: 84
            font.pixelSize: 24
            opacity: 0.6
            visible: !!page.ready && !page.checks
            text: !page.ready ? "" : (page.ready.status === "ok" ? "API alive" : "API: " + page.ready.status)
                  + (page.ready.version ? "   ·   " + page.ready.version : "")
        }
        Flow {
            x: 24
            y: 76
            width: 612
            spacing: 12
            Repeater {
                model: page.checks || []
                delegate: Rectangle {
                    width: label.implicitWidth + 28
                    height: 44
                    radius: 22
                    color: modelData.healthy ? "#1f3b2a" : "#4a1f1f"
                    QText {
                        id: label
                        anchors.centerIn: parent
                        font.pixelSize: 22
                        color: modelData.healthy ? "#7dffb0" : "#ff9a9a"
                        text: modelData.name + (modelData.latencyMs !== undefined ? "  " + modelData.latencyMs + " ms" : "")
                    }
                }
            }
        }
    }

    // Online now.
    QNumber {
        id: onlineNumber
        x: 30
        y: 262
        height: 160
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 160
        property real shown: page.online === null ? 0 : page.online
        Behavior on shown { NumberAnimation { duration: 800; easing.type: Easing.OutCubic } }
        text: page.online === null ? "--" : page.group(shown)
    }
    QText {
        anchors.left: onlineNumber.right
        anchors.leftMargin: 20
        y: 300
        font.pixelSize: 34
        text: "online"
    }
    QText {
        anchors.left: onlineNumber.right
        anchors.leftMargin: 20
        y: 346
        font.pixelSize: 24
        opacity: 0.5
        text: page.nodesOnline === null ? "" : page.nodesOnline + " nodes up"
    }

    // The dashboard's money and orders, only where omniflow_dashboard is fetched: nothing else has
    // them, and empty cards would only say so.
    Row {
        x: 30
        y: 530
        visible: !!page.dashboard
        spacing: 30
        Item {
            width: 315
            height: 160
            Rectangle {
                anchors.fill: parent
                radius: 20
                color: "#ffffff"
                opacity: 0.1
            }
            QText {
                x: 20
                y: 15
                font.pixelSize: 24
                opacity: 0.6
                text: "Revenue" + (page.window ? " · " + page.window : "")
            }
            QNumber {
                id: revenueNumber
                x: 20
                y: 52
                font.pixelSize: 64
                text: page.revenue ? page.group(page.revenue.paidMinor / 100) : "--"
            }
            // The currency's sign in the text font (the number font has digits only).
            QText {
                anchors.left: revenueNumber.right
                anchors.leftMargin: 8
                anchors.baseline: revenueNumber.baseline
                font.pixelSize: 44
                visible: !!page.revenue
                text: !page.revenue ? "" : ({ RUB: "₽", USD: "$", EUR: "€" })[page.revenue.currency] || page.revenue.currency
            }
            QText {
                x: 20
                y: 120
                font.pixelSize: 22
                opacity: 0.45
                visible: !page.revenue
                text: "set up omniflow_dashboard"
            }
        }
        Item {
            width: 315
            height: 160
            Rectangle {
                anchors.fill: parent
                radius: 20
                color: "#ffffff"
                opacity: 0.1
            }
            QText {
                x: 20
                y: 15
                font.pixelSize: 24
                opacity: 0.6
                text: "Orders"
            }
            QNumber {
                x: 20
                y: 52
                font.pixelSize: 64
                text: page.orderCount === null ? "--" : page.group(page.orderCount)
            }
            Spark {
                anchors.right: parent.right
                anchors.rightMargin: 20
                y: 96
                width: 130
                height: 48
                lineWidth: 3
                values: page.paymentSeries
                tint: "#2ec5ff"
            }
        }
    }

    property Settled settled: Settled { shown: page.visible }
    Timer {
        interval: 15000
        running: page.settled.on
        repeat: true
        triggeredOnStart: true
        onTriggered: page.refresh()
    }
}
