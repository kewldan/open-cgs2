//! What the stock screen loses and how it changes on the way out of QingSnow2App.

/// Stock files not extracted: the translations, and the pages taken out of the settings (the
/// language, the two Qingping apps, the triggered alerts, the system update, the grading standard,
/// the units, the private cloud, the automations and the developer options) with their pictures.
pub const DROP: &[&str] = &[
    "LANG_",
    "Modules/Language/",
    "Modules/QingpingApp/",
    "Main/Views/App/",
    "Modules/OverLimit/",
    "Modules/SystemUpdate/",
    "Modules/Standard/",
    "Modules/Units/",
    "modules/automation/qingping",
    "modules/overlimit/",
    "modules/systemUpdate/",
    "main/label/qingping_iot_app.png",
    "main/label/airmx_app.png",
    "setting/icon/qingpingApp.png",
    "setting/icon/qingpingIoTApp.png",
    "setting/icon/overlimit.png",
    "setting/icon/upgrade.png",
    "setting/icon/standard.png",
    "setting/icon/unit.png",
    "Modules/ThirdMQTT/",
    "Modules/Automation/",
    "Modules/Developer/",
    "Main/Views/AirMX/",
    "setting/icon/automation.png",
    "setting/icon/airmx.png",
    "setting/icon/private.png",
];

/// Extracted all the same: the alert itself, which our "Open a window" shows, and a picture the
/// readings' offsets borrow.
pub const KEEP: &[&str] = &[
    "Modules/OverLimit/OverLimitTrigger.qml",
    "modules/overlimit/delete.png",
];

/// (file, stock text, replacement): each must match once, or the stock app has changed under us.
pub const PATCHES: &[(&str, &str, &str)] = &[
    // The summary's lower row: indoor humidity, CO2 and temperature, one reading a card, in place of
    // the outdoor AQI, the UV index and the no-driving day (a Beijing rule).
    (
        "Main/Views/Summary/SummaryView.qml",
        r#"                Card {
                    id: uvCard
                    enabled: false
                    color: locationController.weatherData.uvColor
                    text: locationController.weatherData.isValid ? locationController.weatherData.uv : "- -"
                    name: qsTr("UV")
                    itemVerticalCenterOffset: global.language === Global.LANG_US ? -5 : -10
                }
                Card {
                    id: drivingCard
                    itemVerticalCenterOffset: global.language === Global.LANG_US ? -5 : -10
                    enabled: false
                    visible: locationController.weatherData.hasDriving
                    hideLevelLine: true
                    name: qsTr("No-Driving")
                    text: locationController.weatherData.noDriving === "None" ? qsTr("None") : locationController.weatherData.noDriving
                    fontSize: locationController.weatherData.noDriving === "None" ? 50 : 60
                }"#,
        r#"                Card {
                    id: co2Card
                    color: airdataController.airCO2.evalutionColor
                    text: airdataController.airCO2.valueString
                    name: "CO2"
                    onClicked: openPage("qrc:/History/CO2/CO2HistoryPage.qml")
                }
                Card {
                    id: indoorCard
                    color: airdataController.airTEMP.evalutionColor
                    text: airdataController.airTEMP.valueString + "°"
                    name: "Temp"
                    onClicked: openPage("qrc:/History/TEMP/TEMPHistoryPage.qml")
                }"#,
    ),
    // The AQI card that opens the row, which becomes humidity.
    (
        "Main/Views/Summary/SummaryView.qml",
        r#"                Card {
                    id: aqiCard
                    color: locationController.weatherData.aqiColor
                    text: locationController.weatherData.isValid ? locationController.weatherData.aqi : "- -"
                    onClicked: openPage("qrc:/Forecast/AQI/AQIPage.qml")
                    name: qsTr("AQI")
                }"#,
        r#"                Card {
                    id: humidityCard
                    color: airdataController.airHUMI.evalutionColor
                    text: airdataController.airHUMI.valueString + "%"
                    name: "Humidity"
                    onClicked: openPage("qrc:/History/HUMI/HUMIHistoryPage.qml")
                }"#,
    ),
    // Our pages among the stock main pages, after the readings (ui/stock/OpenCgs2/Pages).
    (
        "Main/MainPage.qml",
        r#"                        source: "qrc:/Main/Views/AirDatas/AirDatasView.qml"
                    }"#,
        r#"                        source: "qrc:/Main/Views/AirDatas/AirDatasView.qml"
                    }
                    ListElement {
                        name: "cryptoView"
                        source: "qrc:/OpenCgs2/Pages/CryptoView.qml"
                    }
                    ListElement {
                        name: "ratesView"
                        source: "qrc:/OpenCgs2/Pages/RatesView.qml"
                    }
                    ListElement {
                        name: "githubView"
                        source: "qrc:/OpenCgs2/Pages/GithubView.qml"
                    }
                    ListElement {
                        name: "omniflowView"
                        source: "qrc:/OpenCgs2/Pages/OmniflowView.qml"
                    }
                    ListElement {
                        name: "spotifyView"
                        source: "qrc:/OpenCgs2/Pages/SpotifyView.qml"
                    }
                    ListElement {
                        name: "plugView"
                        source: "qrc:/OpenCgs2/Pages/PlugView.qml"
                    }"#,
    ),
    // The main pages sit side by side in a PathView and Qt draws them all, on screen or not: about
    // 114 draw calls a frame, 13 ms of the render thread's 16.6. Hidden while off the screen, a
    // swipe went from about 42 to 55 frames a second, and a page can stop its timers and
    // animations by its own `visible`. Each page is first drawn for 5 seconds wherever it is, so
    // that its shaders, layers and text are made at start-up and not in the swipe that first
    // brings it in (one such frame took 120 ms).
    (
        "Main/MainPage.qml",
        r#"                        width: view.width
                        height: view.height
                        source: model.source
"#,
        r#"                        width: view.width
                        height: view.height
                        source: model.source
                        property bool drawn: false
                        visible: !drawn || (x + width > 0 && x < view.width)
                        Timer {
                            interval: 5000
                            running: loader.status === Loader.Ready
                            onTriggered: loader.drawn = true
                        }
"#,
    ),
    // The small cards under the clock centre their text on the whole card, so a wide value such as
    // "22.5°" runs into the level line on the left; centre it on the space right of the line.
    (
        "Main/Views/Summary/Card.qml",
        r#"    Item {
        height: 90
        width: parent.width
        anchors.centerIn: parent
        anchors.verticalCenterOffset: cardControl.itemVerticalCenterOffset"#,
        r#"    Item {
        height: 90
        anchors.left: hideLevelLine ? parent.left : line.right
        anchors.leftMargin: hideLevelLine ? 0 : 4
        anchors.right: parent.right
        anchors.rightMargin: hideLevelLine ? 0 : 14
        anchors.verticalCenter: parent.verticalCenter
        anchors.verticalCenterOffset: cardControl.itemVerticalCenterOffset"#,
    ),
    // English only: no Language entry.
    (
        "Setting/SettingMenu.qml",
        r#"            /* 系统语言 */
            SettingItem {
                icon: "qrc:/setting/icon/language.png"
                name: qsTr("Language")
                onClicked: gotoPage("qrc:/Modules/Language/LanguagePage.qml")
            }
"#,
        r#""#,
    ),
    // Settings without what open-cgs2 has nothing behind: the two Qingping apps, the triggered
    // alerts, the system update, the grading standard and the units. Their pages are in DROP.
    (
        "Setting/SettingMenu.qml",
        r#"            /* Qingping + */
            SettingItem {
                icon: "qrc:/setting/icon/qingpingApp.png"
                name: qsTr("Qingping+ App")
                onClicked: gotoPage("qrc:/Modules/QingpingApp/QingpingAppPage.qml")
                visible: global.product !== Global.PROD_AIRMX && global.product !== Global.PROD_VELUX
            }
            /* Qingping IoT */
            SettingItem {
                icon: "qrc:/setting/icon/qingpingIoTApp.png"
                name: qsTr("Qingping IoT App")
                onClicked: gotoPage("qrc:/Modules/QingpingApp/QingpingIoTAppPage.qml")
                visible: global.product !== Global.PROD_AIRMX && global.product !== Global.PROD_VELUX
            }

"#,
        r#""#,
    ),
    (
        "Setting/SettingMenu.qml",
        r#"            /*超限提醒*/
            SettingItem {
                icon: "qrc:/setting/icon/overlimit.png"
                name: qsTr("Triggered Alert")
                onClicked: gotoPage("qrc:/Modules/OverLimit/OverLimitPage.qml")
            }

            /* 更新升级 */
            SettingItem {
                icon: "qrc:/setting/icon/upgrade.png"
                name: qsTr("System update")
                onClicked: gotoPage("qrc:/Modules/SystemUpdate/SystemUpdatePage.qml")
                tipVisible: updateController.isNeedUpgrade
            }
"#,
        r#""#,
    ),
    (
        "Setting/SettingMenu.qml",
        r#"            /* 传感器标准 */
            SettingItem {
                icon: "qrc:/setting/icon/standard.png"
                name: qsTr("Standard")
                onClicked: gotoPage("qrc:/Modules/Standard/StandardPage.qml")
            }
            /* 单位配置 */
            SettingItem {
                icon: "qrc:/setting/icon/unit.png"
                name: qsTr("Units")
                onClicked: gotoPage("qrc:/Modules/Units/UnitsPage.qml")
            }
"#,
        r#""#,
    ),
    // With the system update's page goes the bar that offers one,
    (
        "Main/MainPage.qml",
        r#"            NotificationBar {
                y: 20
                z: 10
                text: qsTr("Firmware update available")
                visible: updateController.isNeedNotification
                onClosed: {
                    console.log("忽略新固件")
                    updateController.ignoreVersion()
                }
                onConfirmed: openPage("qrc:/Modules/SystemUpdate/SystemUpdatePage.qml")
            }

"#,
        r#""#,
    ),
    // with the Qingping+ page the main page that advertises it (the stock app hides it once the
    // device is paired),
    (
        "Main/MainPage.qml",
        r#"                    ListElement {
                        name: "appView"
                        source: "qrc:/Main/Views/App/AppView.qml"
                    }
                    Component.onCompleted: {
                        if (!global.isShowAppView || (global.product === Global.PROD_HAIER)) {
                            removePage("appView");
                        }
"#,
        r#"                    Component.onCompleted: {
"#,
    ),
    (
        "Main/MainPage.qml",
        r#"    Connections {
        target: global
        function onIsShowAppViewChanged() {
            if (!global.isShowAppView) {
                removePage("appView")
            }
        }
    }
"#,
        r#""#,
    ),
    // and with the grading standard's page the line that names the standard, and opens the page, on
    // the readings' About pages.
    (
        "Qing/Frames/QAboutPage.qml",
        r#"            Item {
                Layout.alignment: Qt.AlignHCenter
                Layout.preferredWidth: 660
                Layout.preferredHeight: 30
                visible: control.standardVisable
                Row {
                    anchors.fill: parent
                    spacing: 5
                    QText {
                        anchors.verticalCenter: parent.verticalCenter
                        font.weight: Font.Light
                        text: global.standard === Global.STANDARD_US ? qsTr("US Standard") : global.standard === Global.STANDARD_EU ? qsTr("EU Standard") : qsTr("China Standard")
                        MouseArea {
                            anchors.fill: parent
                            anchors.margins: -20
                            onClicked: openPage("qrc:/Modules/Standard/StandardPage.qml")
                        }
                    }
                    Image {
                        anchors.verticalCenter: parent.verticalCenter
                        source: "qrc:/common/enter.png"
                    }
                }
            }
"#,
        r#""#,
    ),
    // The island (ui/stock/OpenCgs2/Island.qml) shows on the main pages only: the window's two
    // stacks and the main page's own tell it how deep they are, and the page dots, which sit where
    // it does, make way for it.
    (
        "main.qml",
        r#"    QStackView {
        id: stackView1
"#,
        r#"    Binding {
        target: island
        property: "windowDepth"
        value: stackView1.depth * stackView2.depth
    }
    QStackView {
        id: stackView1
"#,
    ),
    (
        "Main/MainPage.qml",
        r#"    QStackView {
        id: stackView
"#,
        r#"    Binding {
        target: island
        property: "mainDepth"
        value: stackView.depth
    }
    QStackView {
        id: stackView
"#,
    ),
    (
        "Main/MainPage.qml",
        r#"                anchors.topMargin: 30
                anchors.horizontalCenter: parent.horizontalCenter
"#,
        r#"                anchors.topMargin: 30
                anchors.horizontalCenter: parent.horizontalCenter
                opacity: island.shown ? 0 : 1
                Behavior on opacity { NumberAnimation { duration: 200 } }
"#,
    ),
    // The status bar's battery: the charge inside it, without the percent sign (BatteryIcon.qml).
    (
        "Main/Header/HeaderBar.qml",
        r#"import Qing.Styles 1.0
"#,
        r#"import Qing.Styles 1.0
import "qrc:/OpenCgs2"
"#,
    ),
    (
        "Main/Header/HeaderBar.qml",
        r#"        BatteryIndicator {
"#,
        r#"        BatteryIcon {
"#,
    ),
    // Settings without the private cloud (a Qingping MQTT server's details, read-only, which
    // open-cgs2 does not use; Home Assistant's broker is in config.json), whose page is in DROP. In
    // its place, the QR code of the alarms' page for a phone.
    (
        "Setting/SettingMenu.qml",
        r#"            /* 私有化信息界面 */
            SettingItem {
                icon: "qrc:/setting/icon/private.png"
                name: qsTr("Private Cloud")
                onClicked: gotoPage("qrc:/Modules/ThirdMQTT/ThirdMqttPage.qml")
//                visible: global.thirdMqttList.length > 0
            }
"#,
        r#"            SettingItem {
                icon: "qrc:/setting/icon/phoneapp.png"
                name: "Phone"
                onClicked: gotoPage("qrc:/OpenCgs2/Pages/PhonePage.qml")
            }
"#,
    ),
    // Settings without the automations (AIRMX and the Mi, Qingping, Haier and JD apps' devices)
    // and the developer options (test sounds, log upload, a factory test mode), which all needed
    // the stock app's C++; the About page's hidden taps to the last two go as well. Their pages
    // are in DROP.
    (
        "Setting/SettingMenu.qml",
        r#"            /* AIRMX */
            SettingItem {
                icon: "qrc:/setting/icon/automation.png"
                name: qsTr("AIRMX")
                onClicked: gotoPage("qrc:/Modules/Automation/Airmx/AirmxPage.qml")
                visible: global.product === Global.PROD_AIRMX
            }
"#,
        "",
    ),
    (
        "Setting/SettingMenu.qml",
        r#"            /* 智能设备 */
            SettingItem {
                icon: "qrc:/setting/icon/automation.png"
                name: qsTr("Automation")
                onClicked: gotoPage("qrc:/Modules/Automation/AutomationPage.qml")
                visible: global.product !== Global.PROD_AIRMX && global.product !== Global.PROD_VELUX
            }
"#,
        "",
    ),
    (
        "Setting/SettingMenu.qml",
        r#"            /* 开发者模式 */
            SettingItem {
                icon: "qrc:/setting/icon/reset.png"
                name: qsTr("Developer Options")
                visible: false
                onClicked: gotoPage("qrc:/Modules/Developer/DeveloperPage.qml")
            }
"#,
        "",
    ),
    (
        "Modules/About/AboutPage.qml",
        r#"import "../Developer"
"#,
        "",
    ),
    (
        "Modules/About/AboutPage.qml",
        r#"                        if (count > 5) {
                            count = 0
                            if (model.index === 0) {
                                console.log("Open Developer")
                                mainStackView.push(developerPage)
                            } else if (model.index === 3 || model.index === 2) {
                                // 第三个或第四个
                                console.log("Open Text Mode")
                                mainStackView.push(testPage)
                            }
                        }
"#,
        "",
    ),
    (
        "Modules/About/AboutPage.qml",
        r#"    Component {
        id: developerPage
        DeveloperPage {
            onExited: control.mainStackView.pop(null)
        }
    }
"#,
        "",
    ),
    (
        "Modules/About/AboutPage.qml",
        r#"    Component {
        id: testPage
        TestMode {
            onExited: control.mainStackView.pop(null)
        }
    }
"#,
        "",
    ),
    // and the settings no longer open them on start in a test mode.
    (
        "Setting/SettingPage.qml",
        r#"    Component.onCompleted: {
        const testMode = developerController.testMode
        if (testMode) {
            console.log("test_mode", testMode)
            if (testMode === 'developer') {
                loader.source = "../Modules/Developer/DeveloperPage.qml"
                developerController.testMode = ""
            } else {
                loader.source = "../Modules/Developer/TestMode.qml"
            }
            stackView.push(loader)
        }
    }
"#,
        "",
    ),
];
