import QtQml 2.14

// Prices for the Crypto and Rates pages: coins from Binance (24-hour ticker every 30 s, half-hour
// candles every 5 min) and the Central Bank of Russia's rates from cbr-xml-daily.ru (hourly, with
// the last 30 published days walked back once a day). Each list is replaced whole when it changes,
// so the pages' bindings see it.
QtObject {
    id: market

    // [symbol, Binance pair, name] of each coin shown, the first one big.
    property var coinList: [["BTC", "BTCUSDT", "Bitcoin"], ["ETH", "ETHUSDT", "Ethereum"], ["SOL", "SOLUSDT", "Solana"]]
    // [CBR code, name] of the currencies shown against the rouble, the first one big.
    property var currencyList: [["USD", "US Dollar"], ["EUR", "Euro"], ["CNY", "Chinese Yuan"]]

    // Tickers as TickerPage shows them: {symbol, name, unit, value, change, changeText, history}.
    property var coins: coinList.map(function(c) { return blank(c[0], c[2], "USD"); })
    property var rates: currencyList.map(function(c) { return blank(c[0] + "/RUB", c[1], "RUB"); })
    property bool coinsLive: false
    property bool ratesLive: false

    function blank(symbol, name, unit) {
        return { symbol: symbol, name: name, unit: unit, value: NaN, change: 0, changeText: "", history: [] };
    }

    function get(url, done) {
        var x = new XMLHttpRequest();
        x.onreadystatechange = function() {
            if (x.readyState !== XMLHttpRequest.DONE)
                return;
            var v = null;
            if (x.status === 200) {
                try {
                    v = JSON.parse(x.responseText);
                } catch (e) {}
            }
            done(v);
        };
        x.open("GET", url);
        x.send();
    }

    function percent(p) {
        var r = Math.round(p * 100) / 100;
        return (r > 0 ? "+" : "") + (r === 0 ? "0.00" : r.toFixed(2)) + " %";
    }

    function updateCoins() {
        var pairs = coinList.map(function(c) { return '"' + c[1] + '"'; }).join(",");
        get("https://api.binance.com/api/v3/ticker/24hr?symbols=" + encodeURIComponent("[" + pairs + "]"), function(v) {
            if (!v || !v.length)
                return;
            var next = coins.slice();
            v.forEach(function(t) {
                var i = coinList.findIndex(function(c) { return c[1] === t.symbol; });
                if (i < 0)
                    return;
                var c = Object.assign({}, next[i]);
                c.value = Number(t.lastPrice);
                c.change = Number(t.priceChangePercent);
                c.changeText = percent(c.change);
                next[i] = c;
            });
            coins = next;
            coinsLive = true;
        });
    }

    function updateCandles() {
        coinList.forEach(function(pair, i) {
            get("https://api.binance.com/api/v3/klines?interval=30m&limit=48&symbol=" + pair[1], function(v) {
                if (!v || !v.length)
                    return;
                var next = coins.slice();
                next[i] = Object.assign({}, next[i], { history: v.map(function(k) { return Number(k[4]); }) });
                coins = next;
            });
        });
    }

    function applyRates(day, history) {
        var next = currencyList.map(function(c, i) {
            var code = c[0], r = Object.assign({}, rates[i]);
            var v = day.Valute[code];
            if (!v)
                return r;
            r.value = v.Value / v.Nominal;
            var prev = v.Previous / v.Nominal;
            r.change = (r.value - prev) / prev * 100;
            var diff = Math.round((r.value - prev) * 100) / 100;
            r.changeText = (diff > 0 ? "+" : "") + (diff === 0 ? "0.00" : diff.toFixed(2)) + "  " + percent(r.change);
            if (history)
                r.history = history.map(function(d) { return d.Valute[code] ? d.Valute[code].Value / d.Valute[code].Nominal : r.value; });
            return r;
        });
        rates = next;
        ratesLive = true;
    }

    property var lastHistoryDay: ""

    function updateRates() {
        get("https://www.cbr-xml-daily.ru/daily_json.js", function(day) {
            if (!day || !day.Valute)
                return;
            applyRates(day, null);
            if (lastHistoryDay === day.Date)
                return;
            // The days before, one archive file each, oldest first once all have come.
            var days = [day];
            (function back(url, n) {
                if (n === 0 || !url) {
                    lastHistoryDay = day.Date;
                    applyRates(day, days.reverse());
                    return;
                }
                get("https:" + url, function(d) {
                    if (!d || !d.Valute) {
                        back(null, 0);
                        return;
                    }
                    days.push(d);
                    back(d.PreviousURL, n - 1);
                });
            })(day.PreviousURL, 29);
        });
    }

    property Timer coinTimer: Timer {
        interval: 30000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: market.updateCoins()
    }
    property Timer candleTimer: Timer {
        interval: 300000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: market.updateCandles()
    }
    property Timer rateTimer: Timer {
        interval: 3600000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: market.updateRates()
    }
}
