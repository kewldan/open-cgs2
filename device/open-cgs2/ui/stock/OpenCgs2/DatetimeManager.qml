import QtQml 2.14

// The stock datetimeManager: the time and date as the stock QML shows them, ticking every second.
QtObject {
    id: manager
    property bool isInitialized: true
    property bool isAutomatically: true
    property bool clock24: true
    property date now: new Date()

    function pad(n) { return n < 10 ? "0" + n : "" + n; }

    property QtObject datetimeData: QtObject {
        readonly property date d: manager.now
        readonly property int hour12: d.getHours() % 12 === 0 ? 12 : d.getHours() % 12
        readonly property string hourString: manager.clock24 ? manager.pad(d.getHours()) : manager.pad(hour12)
        readonly property string minuteString: manager.pad(d.getMinutes())
        readonly property string apString: manager.clock24 ? "" : (d.getHours() < 12 ? "AM" : "PM")
        readonly property string timeStringFormat1: hourString + ":" + minuteString
        readonly property string timeStringFormat2: timeStringFormat1 + (apString ? " " + apString : "")
        readonly property string weekString: Qt.locale().dayName(d.getDay(), Locale.ShortFormat)
        readonly property string dayString: Qt.formatDate(d, "MM/dd")
        readonly property string dateStringFormat1: Qt.formatDate(d, "yyyy/MM/dd")
        readonly property string dateStringFormat2: Qt.formatDate(d, "yyyy-MM-dd")
        function getHour() { return d.getHours(); }
        function getMinute() { return d.getMinutes(); }
        function getSecond() { return d.getSeconds(); }
        function getHour24String() { return manager.pad(d.getHours()); }
        function getMinuteString() { return manager.pad(d.getMinutes()); }
        function getYearString() { return "" + d.getFullYear(); }
        function getMonthString() { return manager.pad(d.getMonth() + 1); }
        function getDayString() { return manager.pad(d.getDate()); }
    }
    property QtObject timezoneConfig: QtObject {
        property var timezoneList: []
        property int timezoneIndex: 0
        property string description: ""
        property string gmt: ""
        function getTimezoneIndex() { return timezoneIndex; }
    }
    property QtObject nightTimer: QtObject {
        // When the screen is off at night; ScreenManager keeps it in screen.json.
        property bool enabled: false
        property int startMinutes: 0
        property int endMinutes: 480
        readonly property string startMinutesString: manager.pad(Math.floor(startMinutes / 60)) + ":" + manager.pad(startMinutes % 60)
        readonly property string endMinutesString: manager.pad(Math.floor(endMinutes / 60)) + ":" + manager.pad(endMinutes % 60)
    }

    function setTime(h, m) {}
    function setDate(y, mo, d) {}

    property Timer tick: Timer {
        interval: 1000
        running: true
        repeat: true
        onTriggered: manager.now = new Date()
    }
}
