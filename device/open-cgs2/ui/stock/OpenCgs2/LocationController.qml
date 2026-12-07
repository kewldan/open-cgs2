import QtQml 2.14

// The stock locationController: the city and the weather. No source yet, so the weather is not
// valid and its cards show that.
QtObject {
    property string cityName: ""
    property string autoCityName: ""
    property bool isAutoCity: true
    property QtObject weatherData: QtObject {
        property bool isValid: false
        property string temperature: "--"
        property string minimumTemperature: "--"
        property string maximumTemperature: "--"
        property string skycon: "CLEAR_DAY"
        property string aqi: "--"
        property color aqiColor: "#00d55b"
        property color temperatureColor: "#ffffff"
        property string uv: "--"
        property color uvColor: "#ffffff"
        property string noDriving: "None"
        property bool hasDriving: false
    }
    property var weatherFHList: []
    property var weatherFDList: []
    property var aqiFHList: []
    property var aqiFDList: []
    signal weatherForecastChanged()
    signal aqiForecastChanged()
    function selectCity(city) {}
    function getWeatherForecast() {}
    function getAQIForecast() {}
    function fuzzySearchCity(text) { return []; }
}
