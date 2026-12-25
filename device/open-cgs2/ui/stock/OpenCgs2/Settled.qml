import QtQml 2.14

// Whether a page has come to rest on the screen. A page is `visible` from the first pixel of the
// swipe that brings it in; what it asks for and starts then would land in the middle of the swipe,
// so it waits for `on`. A swipe that begins from the page leaves `on` as it is until the page is gone.
QtObject {
    id: settled
    property bool shown: false
    readonly property bool still: !uiPrefs.swiping
    property bool on: false
    // A moment later: the pages move a first pixel before they say that they are moving.
    property Timer rest: Timer {
        interval: 100
        running: settled.shown && settled.still && !settled.on
        onTriggered: settled.on = true
    }
    onShownChanged: if (!shown) on = false
}
