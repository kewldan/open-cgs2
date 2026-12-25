import QtQuick 2.14

// What Spotify plays, for the Spotify page and the island (Island.qml). /userdata/open-cgs2/
// spotify.json holds {"client_id", "client_secret", "refresh_token"}, written by
// scripts/spotify-auth.py. Asks every 4 s while the page is on the screen, every 10 s otherwise, and
// not at all while the screen is off.
Item {
    id: spotify
    visible: false

    property var config: null
    property string accessToken: ""
    property double tokenUntil: 0
    // {title, artist, album, cover, duration, progress, playing, at} or null when nothing plays;
    // `at` is when the answer came (ms since 1970), `progress` where the track was then.
    property var track: null
    property string trackId: ""
    property string notice: ""
    // Set by the page while it is on the screen.
    property bool pageVisible: false
    readonly property bool playing: track !== null && track.playing === true

    // Where the track is now, run on from the last answer.
    function positionNow() {
        if (!track)
            return 0;
        var p = track.progress + (track.playing ? Date.now() - track.at : 0);
        return Math.max(0, Math.min(track.duration, p));
    }

    // The smallest cover still as large as the 300 px it is shown at, from Spotify's Fastly
    // CDN: i.scdn.co (Akamai), the address the API gives, does not answer from some networks.
    function coverUrl(images) {
        if (!images || !images.length)
            return "";
        var best = images[0];
        images.forEach(function(i) {
            if (i.width >= 300 && i.width < best.width)
                best = i;
        });
        return best.url.replace("https://i.scdn.co/image/", "https://image-cdn-fa.spotifycdn.com/image/");
    }

    function request(method, url, done) {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            uiPrefs.whenStill(function() {
                var v = null;
                try {
                    v = x.responseText ? JSON.parse(x.responseText) : null;
                } catch (e) {}
                if (done)
                    done(x.status, v);
            });
        };
        x.open(method, url);
        return x;
    }

    function withToken(then) {
        if (!config)
            return;
        if (accessToken && Date.now() < tokenUntil)
            return then();
        var x = request("POST", "https://accounts.spotify.com/api/token", function(status, v) {
            if (status === 200 && v && v.access_token) {
                accessToken = v.access_token;
                tokenUntil = Date.now() + (v.expires_in - 60) * 1000;
                notice = "";
                then();
            } else {
                notice = "Spotify did not take the saved login";
            }
        });
        x.setRequestHeader("Authorization", "Basic " + Qt.btoa(config.client_id + ":" + config.client_secret));
        x.setRequestHeader("Content-Type", "application/x-www-form-urlencoded");
        x.send("grant_type=refresh_token&refresh_token=" + encodeURIComponent(config.refresh_token));
    }

    // The player's state (/me/player, which follows pauses and skips more closely than
    // /me/player/currently-playing). Only Spotify's "nothing plays" clears the track: a failed or
    // throttled request, or the moment between two tracks, keeps the last one.
    property int misses: 0
    function poll() {
        withToken(function() {
            var x = request("GET", "https://api.spotify.com/v1/me/player?additional_types=episode", function(status, v) {
                if (status === 401) {
                    accessToken = "";
                    return;
                }
                if (status === 204 || (status === 200 && v && !v.item && !v.is_playing)) {
                    // Twice in a row, so one odd answer does not blank the page.
                    if (++misses >= 2)
                        track = null;
                    return;
                }
                if (status !== 200 || !v || !v.item)
                    return;
                misses = 0;
                var it = v.item, images = it.album ? it.album.images : (it.images || []);
                trackId = it.id || it.uri || it.name;
                track = { title: it.name, artist: it.artists ? it.artists.map(function(a) { return a.name; }).join(", ") : (it.show ? it.show.name : ""),
                          album: it.album ? it.album.name : "", cover: coverUrl(images),
                          duration: it.duration_ms, progress: v.progress_ms || 0, playing: v.is_playing === true, at: Date.now() };
            });
            x.setRequestHeader("Authorization", "Bearer " + accessToken);
            x.send();
        });
    }

    // Previous, play/pause, next and seek (Spotify Premium only). The body is never empty: Spotify
    // answers a PUT or POST without a Content-Length with 411.
    function control(method, what) {
        withToken(function() {
            var x = request(method, "https://api.spotify.com/v1/me/player/" + what, function(status, v) {
                if (status >= 200 && status < 300)
                    notice = "";
                else if (status === 403)
                    notice = "Controls need Spotify Premium";
                else if (status === 404)
                    notice = "No Spotify device is active";
                else if (status === 401 && v && v.error && v.error.message === "Permissions missing")
                    notice = "Controls need a new sign-in: scripts/spotify-auth.py";
                else if (status === 401)
                    accessToken = "";
                else
                    notice = "Spotify answered " + status + (v && v.error && v.error.message ? ": " + v.error.message : "");
                later.restart();
            });
            x.setRequestHeader("Authorization", "Bearer " + accessToken);
            x.setRequestHeader("Content-Type", "application/json");
            x.send("{}");
        });
        if (!track)
            return;
        if (what === "pause" || what === "play")
            track = Object.assign({}, track, { playing: what === "play", progress: positionNow(), at: Date.now() });
    }

    function seek(ms) {
        if (!track)
            return;
        ms = Math.max(0, Math.min(track.duration - 1000, Math.round(ms)));
        track = Object.assign({}, track, { progress: ms, at: Date.now() });
        control("PUT", "seek?position_ms=" + ms);
    }

    Timer {
        id: later
        interval: 500
        onTriggered: spotify.poll()
    }
    Timer {
        interval: spotify.pageVisible ? 4000 : 10000
        running: spotify.config !== null && screenManager.isScreenOn
        repeat: true
        triggeredOnStart: true
        onTriggered: spotify.poll()
    }
    onPageVisibleChanged: if (pageVisible) uiPrefs.whenStill(poll)

    function load() {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            var v = null;
            try {
                v = JSON.parse(x.responseText);
            } catch (e) {}
            // Another sign-in: nothing of the last one holds.
            accessToken = "";
            notice = "";
            config = v && v.client_id && v.client_secret && v.refresh_token ? v : null;
            if (config)
                poll();
            else
                track = null;
        };
        x.open("GET", "file:///userdata/open-cgs2/spotify.json");
        x.send();
    }
    Component.onCompleted: load()
}
