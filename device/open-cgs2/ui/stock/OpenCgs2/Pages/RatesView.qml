import QtQuick 2.14
import ".."

// The Central Bank of Russia's rates against the rouble, a page of the stock screen's main pages.
TickerPage {
    items: market.rates
    live: market.ratesLive
    period: "30 days"
}
