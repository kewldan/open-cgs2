import QtQuick 2.14
import ".."

// Coins against the dollar, a page of the stock screen's main pages.
TickerPage {
    id: page
    items: market.cryptoItems
    live: market.coinsLive
    period: "24 h"
    property Settled settled: Settled { shown: page.visible }
    Binding {
        target: market
        property: "watched"
        value: page.settled.on
    }
}
