import QtQml 2.14

// The stock app's small helpers, and what is left of its objects with nothing behind them.
QtObject {
    // The keyboard's easter egg (a word typed in a text field) has nothing to start.
    property QtObject developerController: QtObject {
        function startEggs() {}
    }
    // The alert's page ("Open a window" is ours) tells it to stop the sound.
    property QtObject overLimitManager: QtObject {
        function stopPlay() {}
    }
    property QtObject buttonManager: QtObject {
        signal pressButton()
        signal releaseButton()
    }
    property QtObject qmlUtils: QtObject {
        function isErrorData(v) { return v === undefined || v === null || v === "" || v === "--" || isNaN(Number(v)); }
        function valueValid(v) { return !isErrorData(v); }
        function getHourFromMinutes(m) { return Math.floor(m / 60); }
        function getMinuteFromMinutes(m) { return m % 60; }
        function getAirRange(type) { return [0, 100]; }
    }
}
