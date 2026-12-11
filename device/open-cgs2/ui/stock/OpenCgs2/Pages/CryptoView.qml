import QtQuick 2.14
import ".."

// Coins against the dollar, a page of the stock screen's main pages.
TickerPage {
    items: market.cryptoItems
    live: market.coinsLive
    period: "24 h"
}
