import QtQml 2.14
import "cache.js" as Cache

// Prices for the Crypto and Rates pages: coins from Binance (24-hour ticker every 30 s, half-hour
// candles every 5 min) and the Central Bank of Russia's rates from cbr-xml-daily.ru (hourly, with
// the last 30 published days walked back once a day). Each list is replaced whole when it changes,
// so the pages' bindings see it.
//
// /userdata/open-cgs2/market.json names the coins and currencies: {"coins": [{"symbol", "pair",
// "name"}], "currencies": [{"code", "name"}]}. portfolio.json holds what you own: {"BTC": 0.05, "ETH": {"amount": 1.2,
// "cost": 2400}}, amounts in coins and costs (optional) in dollars paid. With it the Crypto page
// leads with the portfolio's worth, its day and, with costs, its profit; its coins are the ones
// shown.
QtObject {
    id: market

    // [symbol, Binance pair, name] of each coin shown, the first one big.
    property var coinList: [["BTC", "BTCUSDT", "Bitcoin"], ["ETH", "ETHUSDT", "Ethereum"], ["SOL", "SOLUSDT", "Solana"]]
    // [CBR code, name] of the currencies shown against the rouble, the first one big.
    property var known: coinList
    property var currencyList: [["USD", "US Dollar"], ["EUR", "Euro"], ["CNY", "Chinese Yuan"]]

    // Tickers as TickerPage shows them: {symbol, name, unit, value, change, changeText, history}.
    property var coins: coinList.map(function(c) { return blank(c[0], c[2], "USD"); })
    property var rates: currencyList.map(function(c) { return blank(c[0] + "/RUB", c[1], "RUB"); })
    property bool coinsLive: false
    // {symbol: {amount, cost}} from portfolio.json; empty without one.
    property var holdings: ({})
    // The Crypto page's tickers: the portfolio first when there is one, then the coins with what
    // you hold of each.
    readonly property var cryptoItems: {
        var keys = Object.keys(holdings);
        if (keys.length === 0)
            return coins;
        var total = 0, before = 0, cost = 0, allCost = true, sum = null, complete = true;
        var items = coins.map(function(c) {
            var h = holdings[c.symbol];
            if (!h || isNaN(c.value)) {
                complete = complete && !h;
                return c;
            }
            var worth = h.amount * c.value;
            total += worth;
            before += worth / (1 + c.change / 100);
            if (h.cost > 0)
                cost += h.cost;
            else
                allCost = false;
            if (c.history.length > 1 && (sum === null || sum.length === c.history.length)) {
                sum = sum || c.history.map(function() { return 0; });
                c.history.forEach(function(p, i) { sum[i] += p * h.amount; });
            } else {
                sum = [];
            }
            return Object.assign({}, c, { name: amount(h.amount) + " " + c.symbol + "  $" + group(worth) });
        });
        var day = total - before, pct = before > 0 ? day / before * 100 : 0;
        var profit = allCost && cost > 0 ? "P/L " + (total >= cost ? "+$" : "-$") + group(Math.abs(total - cost))
                                           + "  " + percent((total - cost) / cost * 100) : keys.length + " coins";
        return [{ symbol: "Portfolio", name: profit, unit: "USD", value: complete ? total : NaN, change: pct,
                  changeText: (day >= 0 ? "+$" : "-$") + group(Math.abs(day)) + "  " + percent(pct),
                  history: sum || [] }].concat(items);
    }

    function group(v) {
        var whole = Math.round(v).toString(), out = "";
        while (whole.length > 3) {
            out = "," + whole.slice(-3) + out;
            whole = whole.slice(0, -3);
        }
        return whole + out;
    }
    function amount(v) {
        return v >= 100 ? String(Math.round(v)) : String(Number(v.toPrecision(4)));
    }
    property bool ratesLive: false

    function blank(symbol, name, unit) {
        return { symbol: symbol, name: name, unit: unit, value: NaN, change: 0, changeText: "", history: [] };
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

    function percent(p) {
        var r = Math.round(p * 100) / 100;
        return (r > 0 ? "+" : "") + (r === 0 ? "0.00" : r.toFixed(2)) + " %";
    }

    function updateCoins() {
        coinsAsked = Date.now();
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
        candlesAsked = Date.now();
        coinList.forEach(function(pair, i) {
            get("https://api.binance.com/api/v3/klines?interval=30m&limit=48&symbol=" + pair[1], function(v) {
                // The list may have changed meanwhile.
                if (!v || !v.length || !coinList[i] || coinList[i][1] !== pair[1])
                    return;
                var next = coins.slice();
                next[i] = Object.assign({}, next[i], { history: v.map(function(k) { return Number(k[4]); }) });
                coins = next;
                if (coinsLive)
                    Cache.save("coins", coins, 60000);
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
        if (history)
            Cache.save("rates", rates, 0);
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

    // Set by the Crypto page while it is on the screen; otherwise prices are only kept warm, and
    // nothing is asked in the dark. A timer that starts again asks at once, one whose interval
    // changes does not, so the page asks for what is older than it would be there.
    property bool watched: false
    property double coinsAsked: 0
    property double candlesAsked: 0
    onWatchedChanged: {
        if (!watched)
            return;
        if (Date.now() - coinsAsked >= 30000)
            updateCoins();
        if (Date.now() - candlesAsked >= 300000)
            updateCandles();
    }
    property Timer coinTimer: Timer {
        interval: market.watched ? 30000 : 300000
        running: screenManager.isScreenOn
        repeat: true
        triggeredOnStart: true
        onTriggered: market.updateCoins()
    }
    property Timer candleTimer: Timer {
        interval: market.watched ? 300000 : 1800000
        running: screenManager.isScreenOn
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

    // The last prices, until fresh ones come; only for the same coins and currencies.
    function restore(cached, list, live) {
        if (!cached || cached.length !== list.length)
            return null;
        for (var i = 0; i < list.length; i++)
            if (!cached[i] || cached[i].symbol !== list[i].symbol)
                return null;
        return live ? null : cached;
    }

    Component.onCompleted: load()

    // Both files, at the start and when the control panel changes one.
    property bool started: false
    function load() {
        get("file:///userdata/open-cgs2/market.json", function(m) {
            get("file:///userdata/open-cgs2/portfolio.json", function(p) {
                show(m || {}, p || {});
            });
        });
    }

    function show(m, p) {
        if (m.coins && m.coins.length)
            known = m.coins.map(function(c) { return [c.symbol, c.pair, c.name || c.symbol]; });
        var h = {}, list = [];
        Object.keys(p).forEach(function(sym) {
            var e = p[sym], s = sym.toUpperCase();
            h[s] = typeof e === "number" ? { amount: e, cost: 0 } : { amount: Number(e.amount) || 0, cost: Number(e.cost) || 0 };
            list.push(known.find(function(c) { return c[0] === s; }) || [s, s + "USDT", s]);
        });
        if (list.length === 0)
            list = known;
        var first = !started, before = JSON.stringify(coinList);
        if (JSON.stringify(list) !== before) {
            coins = list.map(function(c) { return coins.find(function(o) { return o.symbol === c[0]; }) || blank(c[0], c[2], "USD"); });
            coinList = list;
            coinsLive = false;
        }
        holdings = h;
        var money = m.currencies && m.currencies.length ? m.currencies.map(function(c) { return [c.code, c.name || c.code]; }) : currencyList;
        var moved = JSON.stringify(money) !== JSON.stringify(currencyList);
        if (moved) {
            rates = money.map(function(c) { return blank(c[0] + "/RUB", c[1], "RUB"); });
            currencyList = money;
            lastHistoryDay = "";
        }
        if (first) {
            started = true;
            Cache.load("coins", function(v) {
                var c = restore(v, coins, coinsLive);
                if (c)
                    coins = c;
            });
            Cache.load("rates", function(v) {
                var r = restore(v, rates, ratesLive);
                if (r)
                    rates = r;
            });
        }
        if (JSON.stringify(list) !== before) {
            updateCoins();
            updateCandles();
        }
        if (moved)
            updateRates();
    }
}
