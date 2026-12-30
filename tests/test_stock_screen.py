"""The stock screen, on files of the test's own, follows the documents panel writes (docs/panel.md).

Needs a copy of the stock app (../stock/QingSnow2App, or STOCK_APP) and PyQt5; skipped without the app.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import unittest
import wave

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
os.environ.setdefault("QT_QUICK_BACKEND", "software")
os.environ.setdefault("QML_XHR_ALLOW_FILE_READ", "1")
os.environ.setdefault("QML_XHR_ALLOW_FILE_WRITE", "1")

from PyQt5.QtCore import QPoint, Qt, QUrl
from PyQt5.QtGui import QGuiApplication
from PyQt5.QtNetwork import QNetworkAccessManager, QNetworkRequest
from PyQt5.QtQml import QJSValue, QQmlApplicationEngine, QQmlExpression, QQmlNetworkAccessManagerFactory
from PyQt5.QtQuick import QQuickWindow  # noqa: F401, so that the root object comes back as one
from PyQt5.QtTest import QTest

APP = QGuiApplication.instance() or QGuiApplication([])
REPO = Path(__file__).resolve().parents[1]
STOCK = Path(os.environ.get("STOCK_APP", REPO.parent / "stock/QingSnow2App"))
UI = REPO / "device/open-cgs2/ui/stock"
OURS = [p.name for p in UI.rglob("*.qml")]


class Offline(QNetworkAccessManager):
    """Files only: the pages' requests to the internet go nowhere."""

    def createRequest(self, op, request, data=None):
        if request.url().scheme() in ("http", "https"):
            request = QNetworkRequest(QUrl("file:///nonexistent"))
        return super().createRequest(op, request, data)


class OfflineFactory(QQmlNetworkAccessManagerFactory):
    def create(self, parent):
        return Offline(parent)


@unittest.skipUnless(STOCK.is_file(), "no stock app")
class StockScreenTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = Path(tempfile.mkdtemp(prefix="cgs2-screen-"))
        ui = cls.dir / "ui"
        subprocess.run(["cargo", "run", "-q", "-p", "stockui", "--", STOCK, ui], cwd=REPO, check=True, stdout=subprocess.DEVNULL)
        shutil.copytree(UI, ui, dirs_exist_ok=True)
        for f in [*ui.rglob("*.qml"), *ui.rglob("*.js")]:
            text = f.read_text()
            new = text
            for top in ("/userdata/", "/run/open-cgs2/", "/qingping/"):
                new = new.replace(f'"file://{top}', f'"file://{cls.dir}{top}').replace(f'"{top}', f'"{cls.dir}{top}')
            if new != text:
                f.write_text(new)

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.dir)

    def setUp(self):
        self.state, self.run_dir = self.dir / "userdata/open-cgs2", self.dir / "run/open-cgs2"
        for d in (self.state, self.run_dir):
            shutil.rmtree(d, ignore_errors=True)
            d.mkdir(parents=True)
        (self.state / "cache").mkdir()
        self.warnings = []

    def start(self):
        self.factory = OfflineFactory()
        self.engine = QQmlApplicationEngine()
        self.engine.setNetworkAccessManagerFactory(self.factory)
        # The stock files warn on their own; ours must not.
        self.engine.warnings.connect(lambda ws: self.warnings.extend(
            w.toString() for w in ws if Path(w.url().path()).name in OURS))
        self.engine.addImportPath(str(self.dir / "ui"))
        self.engine.load(QUrl.fromLocalFile(str(self.dir / "ui/Root.qml")))
        self.assertTrue(self.engine.rootObjects(), "Root.qml did not load")
        self.root = self.engine.rootObjects()[0]
        self.addCleanup(self.stop)
        self.until("systemPrefs.loaded && uiPrefs.doc.loaded && ringtoneManager.prefs.loaded && screenManager.prefs.loaded && market.started")

    def stop(self):
        self.root.close()
        self.root = None
        self.engine = None
        APP.processEvents()

    def js(self, text):
        e = QQmlExpression(self.engine.contextForObject(self.root), self.root, text)
        value, undefined = e.evaluate()
        self.assertFalse(e.hasError(), e.error().toString())
        return None if undefined else value.toVariant() if hasattr(value, "toVariant") else value

    def until(self, text, seconds=8):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if self.js(text) is True:
                return
            QTest.qWait(50)
        self.fail(f"not in {seconds} s: {text}")

    def write(self, name, value):
        (self.state / f"{name}.json").write_text(json.dumps(value))

    def sync(self, docs=(), cmds=()):
        n = int(time.time() * 1000) + 1
        tmp = self.run_dir / "ui-sync.tmp"
        tmp.write_text(json.dumps({"docs": {d: n for d in docs}, "cmds": [{"n": n, **c} for c in cmds]}))
        tmp.rename(self.run_dir / "ui-sync")

    def read(self, name):
        return json.loads((self.state / f"{name}.json").read_text())

    def pages(self):
        """The main pages' names in order, from the page's own model."""
        def find(item):
            if item.metaObject().className().startswith("QQuickPathView"):
                return item
            for c in item.childItems():
                if (v := find(c)) is not None:
                    return v
            return None
        view = find(self.root.contentItem())
        self.assertIsNotNone(view)
        model = view.property("model")
        self.view = view
        e = self.engine.newQObject(model)
        return [e.property("get").callWithInstance(e, [QJSValue(i)]).property("name").toString()
                for i in range(view.property("count"))]

    def test_documents_apply_while_it_runs(self):
        (self.state / "ringtones.ini").write_text("[General]\nalarmClockVolume=35\noverlimitVolume=20\n")
        (self.state / "screen-prefs.ini").write_text("[General]\nbatteryPercentage=false\n")
        self.start()
        # What the .ini files held moves to the documents.
        QTest.qWait(400)
        self.assertEqual((self.read("sound")["alarm"], self.read("sound")["alert"]), (35, 20))
        self.assertIs(self.read("ui")["battery_percentage"], False)
        self.assertIs(self.js("batteryManager.isShowBatteryPrecentage"), False)
        ours = ["cryptoView", "ratesView", "githubView", "omniflowView", "spotifyView", "plugView"]
        self.assertEqual(self.pages(), ["airDatasView", "summaryView", *ours, "settingView"])

        self.write("sound", {"alarm": 10, "alert": 90, "snooze_minutes": 3, "swell_seconds": 0})
        self.write("ventilation", {"on": True, "limit": 1200, "rearm": 700, "repeat_minutes": 5, "quiet": {"from": "22:00", "to": "07:30"}})
        self.write("ui", {"clock24": False, "battery_percentage": True, "island": {"music": False},
                          "pages": [{"id": "plug", "on": True}, {"id": "crypto", "on": False}, {"id": "rates", "on": True}]})
        self.write("market", {"coins": [{"symbol": "TON", "pair": "TONUSDT", "name": "Toncoin"}], "currencies": [{"code": "KZT", "name": "Tenge"}]})
        self.write("location", {"city": "Tokyo", "latitude": 35.7, "longitude": 139.7})
        self.write("spotify", {"client_id": "a", "client_secret": "b", "refresh_token": "c"})
        self.write("screen", {"auto": False, "level": 700, "idle": 15, "idle_charging": 30, "night": {"on": True, "from": "23:30", "to": "06:15"}})
        self.write("system", {"new_year": False})
        self.sync(["sound", "ventilation", "ui", "market", "location", "spotify", "screen", "system"])
        self.until("ringtoneManager.alarmClockVolume === 10 && ringtoneManager.overlimitVolume === 90")
        self.assertEqual(self.js("alarmManager.snoozeMinutes"), 3)
        self.until("ventilation.limit === 1200 && island.co2Limit === 1200 && ventilation.rearm === 700")
        self.assertIs(self.js("ventilation.quiet(new Date(2026, 1, 1, 23, 0))"), True)
        self.assertIs(self.js("ventilation.quiet(new Date(2026, 1, 1, 7, 30))"), False)
        self.until("!global.is24HModel && !datetimeManager.clock24 && batteryManager.isShowBatteryPrecentage")
        self.assertIs(self.js("island.kinds.music"), False)
        self.until("market.coins.length === 1 && market.coins[0].symbol === 'TON' && market.rates[0].symbol === 'KZT/RUB'")
        self.until("locationController.cityName === 'Tokyo' && spotify.config !== null")
        self.until("screenManager.brightnessValue === 700 && datetimeManager.nightTimer.startMinutesString === '23:30'")
        QTest.qWait(400)
        # Applying a document does not write it back.
        self.assertEqual(self.read("screen")["night"], {"on": True, "from": "23:30", "to": "06:15"})
        self.assertEqual(self.read("sound"), {"alarm": 10, "alert": 90, "snooze_minutes": 3, "swell_seconds": 0})
        self.assertEqual(self.pages(), ["airDatasView", "summaryView", "plugView", "ratesView", "settingView"])
        self.write("portfolio", {"BTC": {"amount": 2, "cost": 100}})
        self.sync(["portfolio"])
        self.until("market.coins[0].symbol === 'BTC' && market.holdings.BTC.amount === 2")
        self.write("portfolio", {})
        self.sync(["portfolio"])
        self.until("market.coins[0].symbol === 'TON' && Object.keys(market.holdings).length === 0")
        self.assertEqual(self.warnings, [])

    def test_rests_while_the_screen_is_dark(self):
        self.start()
        self.until("screenManager.isScreenOn && market.coinTimer.running")
        (self.run_dir / "ui-sync").write_text(json.dumps({"docs": {}, "cmds": [], "screen": False}))
        self.until("!screenManager.isScreenOn && !market.coinTimer.running && !market.candleTimer.running && airdataController.poll.interval === 10000")
        (self.run_dir / "ui-sync").write_text(json.dumps({"docs": {}, "cmds": [], "screen": True}))
        self.until("screenManager.isScreenOn && market.coinTimer.running && airdataController.poll.interval === 2000")
        self.assertIs(self.js("datetimeManager.nightTimer.enabled"), False)
        self.assertEqual(self.warnings, [])

    def test_a_swipe_has_the_frames_to_itself(self):
        self.start()
        names = self.pages()
        QTest.qWait(5500)  # the pages are drawn once wherever they are
        self.view.setProperty("currentIndex", 0)
        QTest.qWait(800)
        self.assertIs(self.js("market.watched"), False)
        self.assertIs(self.js("uiPrefs.swiping"), False)

        # A finger drags the pages as far as they go for it, page by page, to the coins.
        def drag(x):
            QTest.mouseMove(self.root, QPoint(x, 640))
            QTest.qWait(20)

        for _ in names:
            QTest.mousePress(self.root, Qt.LeftButton, Qt.NoModifier, QPoint(650, 640))
            for x in range(640, 100, -40):
                drag(x)
            self.assertIs(self.js("uiPrefs.swiping"), True)
            # What comes meanwhile waits, and the page coming in starts nothing.
            self.assertIs(self.js("market.watched"), False)
            self.js("(function() { spotify.notice = ''; uiPrefs.whenStill(function() { spotify.notice = 'late'; }); })()")
            self.assertEqual(self.js("spotify.notice"), "")
            QTest.mouseRelease(self.root, Qt.LeftButton, Qt.NoModifier, QPoint(120, 640))
            self.until("!uiPrefs.swiping")
            self.assertEqual(self.js("spotify.notice"), "late")
            QTest.qWait(250)
            if self.js("market.watched"):
                break
        self.assertIs(self.js("market.watched"), True)
        self.assertEqual(self.warnings, [])

    def test_the_page_on_show_stays(self):
        self.start()
        names = self.pages()
        self.view.setProperty("currentIndex", names.index("ratesView"))
        QTest.qWait(300)
        self.write("ui", {"pages": [{"id": "rates", "on": True}, {"id": "plug", "on": True}]})
        self.sync(["ui"])
        self.until("uiPrefs.pages.length === 2")
        names = self.pages()
        self.assertEqual(names[self.view.property("currentIndex")], "ratesView")
        self.write("ui", {"pages": [{"id": "rates", "on": False}]})
        self.sync(["ui"])
        self.until("uiPrefs.pages.length === 0")
        self.assertEqual(self.pages(), ["airDatasView", "summaryView", "settingView"])
        self.assertEqual(self.warnings, [])

    def test_the_screen_writes_its_changes(self):
        self.write("sound", {"alarm": 80, "alert": 60, "snooze_minutes": 4, "kept": 1})
        self.write("screen", {"auto": True, "level": 500})
        self.start()
        self.js("ringtoneManager.alarmClockVolume = 55")
        self.js("batteryManager.isShowBatteryPrecentage = false")
        self.js("global.is24HModel = false")
        self.js("screenManager.isAutoBrightness = false")
        self.js("screenManager.brightnessValue = 321")
        self.js("datetimeManager.nightTimer.endMinutes = 450")
        QTest.qWait(600)
        sound = self.read("sound")
        self.assertEqual((sound["alarm"], sound["snooze_minutes"], sound["kept"]), (55, 4, 1))
        self.assertEqual((self.read("ui")["battery_percentage"], self.read("ui")["clock24"]), (False, False))
        screen = self.read("screen")
        self.assertEqual((screen["auto"], screen["level"], screen["night"]["to"]), (False, 321, "07:30"))
        self.assertEqual(self.warnings, [])

    def test_commands_and_alarms(self):
        (self.dir / "ui/ringtones").mkdir(exist_ok=True)
        # One left from before the screen started is not carried out.
        self.run_dir.joinpath("ui-sync").write_text(json.dumps({"docs": {}, "cmds": [{"n": 5, "op": "message", "text": "old", "seconds": 9}]}))
        self.start()
        QTest.qWait(1300)
        self.assertEqual([m.property("text") for m in self.messages()], [""])
        self.sync(cmds=[{"op": "message", "text": "Hello", "seconds": 3}, {"op": "fireworks", "on": True}, {"op": "test_sound", "kind": "alert", "ringtone": "nope"}])
        self.wait(lambda: self.messages()[0].property("shown") and self.messages()[0].property("text") == "Hello")
        self.wait(lambda: self.fireworks().property("playing"))
        self.sync(cmds=[{"op": "fireworks", "on": False}, {"op": "stop_sound"}])
        self.wait(lambda: not self.fireworks().property("playing"))
        self.wait(lambda: not self.messages()[0].property("shown"))

        alarms = [{"alarmId": 4, "hour": 7, "minute": 5, "displayTime": "07:05", "repeatDays": [1, 2], "onoff": False, "delay": True, "ringtoneKey": ""}]
        n = int(time.time() * 1000)
        (self.run_dir / "alarm-cmd").write_text(json.dumps([{"op": "replace", "n": n, "alarms": alarms}]))
        self.wait(lambda: (self.run_dir / "alarm-ack").exists() and (self.run_dir / "alarm-ack").stat().st_size > 0)
        ack = json.loads((self.run_dir / "alarm-ack").read_text())
        self.assertEqual((ack["n"], len(ack["alarms"]), ack["alarms"][0]["onoff"], ack["alarms"][0]["alarmId"]), (n, 1, False, 4))
        self.assertEqual(self.read("alarms"), ack["alarms"])
        self.assertEqual(self.warnings, [])

    def hear(self, command, text="Что-то.", then=("answer",)):
        """Speaks to the island as voice would answer it."""
        d = self.run_dir / "voice"
        d.mkdir(exist_ok=True)
        self.js("voice.start()")
        self.wait(lambda: (d / "cmd").exists() and json.loads((d / "cmd").read_text() or "{}").get("n") == self.js("voice.n"))
        n = json.loads((d / "cmd").read_text())["n"]

        def state(**v):
            (d / "state.tmp").write_text(json.dumps({"n": n, **v}))
            (d / "state.tmp").rename(d / "state")
        state(state="listening")
        self.until("voice.phase === 'listening'")
        state(state="heard", text=text, command=command)
        self.wait(lambda: self.js("voice.phase") in then)

    def aloud(self):
        """What the screen has asked `voice` to say, or None."""
        QTest.qWait(50)
        file = self.run_dir / "voice/say"
        text = json.loads(file.read_text())["text"] if file.exists() else None
        file.unlink(missing_ok=True)
        return text

    def said(self):
        out = self.js("voice.good"), self.js("voice.title"), self.js("voice.detail")
        self.js("voice.rest()")
        return out

    def test_voice_commands(self):
        self.write("screen", {"auto": True, "level": 900})
        self.run_dir.joinpath("sensors").write_text(json.dumps({"temperature": 21.5, "humidity": 40, "co2": 900, "tvoc": 50, "pm25": None, "pm10": None, "noise": 30}))
        self.start()
        self.until("alarmManager.loaded && airdataController.live && island.allowed")

        QTest.qWait(500)  # the window comes up

        # A tap on the page dots listens, one on the island stops.
        QTest.mouseClick(self.root, Qt.LeftButton, Qt.NoModifier, QPoint(360, 40))
        self.until("voice.phase === 'opening' && island.kind === 'voice' && island.shown")
        QTest.qWait(300)
        QTest.mouseClick(self.root, Qt.LeftButton, Qt.NoModifier, QPoint(360, 60))
        self.until("!voice.active")

        self.hear({"op": "ask", "what": "temperature"}, "Какая температура?")
        self.assertEqual(self.aloud(), "Дома 21 и 5 градуса")
        self.assertEqual(self.said(), (True, "Дома 21,5°", "«Какая температура»"))
        self.hear({"op": "ask", "what": "pm25"})
        self.assertIs(self.said()[0], False)
        self.hear({"op": "ask", "what": "air"})
        self.assertEqual(self.aloud(), "Воздух терпимый. Углекислый газ 900")
        self.assertEqual(self.said()[1:], ("Воздух терпимый", "CO2 900 ppm"))
        # Over an island that shows something else: a tap is for that, a long press listens.
        self.js("alarmManager.delayedAlarms = [{ alarmId: 99, at: Date.now() + 600000, triggeredTimes: 0, downcount: '' }]")
        self.until("island.kind === 'alarm' && island.shown")
        QTest.mousePress(self.root, Qt.LeftButton, Qt.NoModifier, QPoint(360, 40))
        self.until("voice.active && island.kind === 'voice'")
        QTest.mouseRelease(self.root, Qt.LeftButton, Qt.NoModifier, QPoint(360, 40))
        QTest.qWait(100)
        self.assertIs(self.js("voice.active"), True)
        self.js("voice.stop()")
        self.assertEqual(self.js("island.kind"), "alarm")
        self.js("alarmManager.delayedAlarms = []")
        self.hear(None, "Расскажи анекдот.")
        self.assertEqual(self.said(), (False, "Не понял", "«Расскажи анекдот»"))

        # Alarms: a new one, the same again, and the next one off.
        for _ in range(2):
            self.hear({"op": "alarm_set", "hour": 7, "minute": 30, "days": [1, 2, 3, 4, 5]})
            self.assertEqual(self.aloud(), "Будильник на 7:30, по будням")
            self.assertEqual(self.said()[1], "Будильник на 07:30, по будням")
        QTest.qWait(100)
        self.assertEqual([(a["hour"], a["minute"], a["repeatDays"], a["onoff"], a["delay"]) for a in self.read("alarms")], [(7, 30, [1, 2, 3, 4, 5], True, True)])
        self.hear({"op": "alarm_in", "minutes": 20})
        self.assertTrue(self.said()[0])
        self.hear({"op": "alarm_off"})
        self.assertIn("Выключен будильник", self.said()[1])
        QTest.qWait(100)
        alarms = {tuple(a["repeatDays"]): a["onoff"] for a in self.read("alarms")}
        self.assertEqual(alarms, {(1, 2, 3, 4, 5): True, (): False})
        self.hear({"op": "alarm_snooze"})
        self.assertIs(self.said()[0], False)

        # Brighter than the light there is, not than the level kept for later.
        (self.run_dir / "light").write_text("20")
        self.js(f"voice.backlight = 'file://{self.run_dir}/light'")
        self.hear({"op": "brightness", "step": 1})
        self.assertEqual(self.said()[1], "Яркость 12%")
        self.assertEqual((self.js("screenManager.brightnessValue"), self.js("screenManager.isAutoBrightness")), (120, False))
        self.hear({"op": "brightness", "auto": True})
        self.assertIs(self.js("screenManager.isAutoBrightness"), True)
        self.said()

        # The plug: only what it confirms is done.
        plug = self.run_dir / "plug.json"
        self.hear({"op": "plug", "on": True})
        self.assertEqual(self.said()[:2], (False, "Розетка не подключена"))
        plug.write_text(json.dumps({"paired": True, "online": True, "on": False}))
        self.aloud()
        self.hear({"op": "plug", "on": True}, then=("thinking",))
        self.wait(lambda: (self.run_dir / "plug-cmd").exists() and (self.run_dir / "plug-cmd").read_text() == "on")
        QTest.qWait(400)
        self.assertEqual(self.js("voice.phase"), "thinking")
        plug.write_text(json.dumps({"paired": True, "online": True, "on": True}))
        self.until("voice.phase === 'answer'")
        self.assertIsNone(self.aloud())
        self.assertEqual(self.said()[:2], (True, "Розетка включена"))

        names = self.pages()
        self.hear({"op": "open", "page": "plug"})
        self.wait(lambda: names[self.view.property("currentIndex")] == "plugView")
        self.said()
        self.hear({"op": "music", "what": "next"})
        self.assertEqual(self.said()[:2], (False, "Spotify не подключён"))

        # Nobody answers.
        shutil.rmtree(self.run_dir / "voice")
        self.js("voice.start()")
        self.until("voice.phase === 'answer' && !voice.good")
        self.assertEqual(self.said()[1], "Голос не отвечает")
        self.assertEqual(self.warnings, [])

    def test_answers_aloud(self):
        self.write("sound", {"alarm": 10, "alert": 90, "snooze_minutes": 3, "swell_seconds": 0, "voice": 40, "voice_night": 5})
        self.write("ventilation", {"quiet": {"from": "00:00", "to": "00:00"}})
        self.start()
        self.until("alarmManager.loaded && ventilation.prefs.loaded && ringtoneManager.voiceVolume === 40 && island.allowed")
        voice = self.run_dir / "voice"

        def speak(seconds):
            """Answers the screen as `voice` would, with silence."""
            self.until("speech.awaited")
            QTest.qWait(50)
            n = int(self.js("speech.n"))
            with wave.open(str(voice / f"said-{n}.wav"), "wb") as w:
                w.setparams((1, 2, 24000, 0, "NONE", ""))
                w.writeframes(bytes(int(seconds * 24000) * 2))
            (voice / "said.tmp").write_text(json.dumps({"n": n, "file": f"said-{n}.wav", "seconds": seconds}))
            (voice / "said.tmp").rename(voice / "said")
            self.until("!speech.awaited")

        # The card stays until the end is heard.
        self.hear({"op": "ask", "what": "time"})
        self.assertRegex(self.aloud(), r"^Сейчас \d+:\d\d$")
        speak(5)
        self.assertEqual((self.js("ringtoneManager.speaking"), self.js("voice.hide.interval")), (True, 6000))
        # A tap cuts it short, and so does an alarm, which keeps the player.
        self.js("voice.stop()")
        self.assertIs(self.js("ringtoneManager.speaking"), False)
        self.hear({"op": "ask", "what": "time"})
        speak(5)
        self.js("ringtoneManager.alarmClockVolume = 0")
        self.js("ringtoneManager.playAlarmRintone('', true)")
        self.js("voice.rest()")
        self.assertIs(self.js("ringtoneManager.speaking"), False)
        self.js("ringtoneManager.stopPlay()")
        # What comes after the card has gone is not played.
        self.hear({"op": "ask", "what": "time"})
        self.js("voice.rest()")
        self.assertIs(self.js("speech.awaited"), False)

        # Louder, quieter and silent; the night has a level of its own.
        self.hear({"op": "speech", "to": "louder"})
        self.assertEqual(self.said()[1], "Громкость голоса 60%")
        self.write("ventilation", {"quiet": {"from": "00:00", "to": "23:59"}})
        self.sync(["ventilation"])
        self.until("speech.level() === 5")
        self.hear({"op": "speech", "to": "quieter"})
        self.assertEqual(self.said()[1], "Громкость голоса 10%")
        self.aloud()
        self.hear({"op": "speech", "to": "off"})
        self.assertIsNone(self.aloud())
        self.said()
        self.hear({"op": "ask", "what": "time"})
        self.assertIsNone(self.aloud())
        self.said()
        QTest.qWait(400)
        self.assertEqual({k: self.read("sound")[k] for k in ("voice", "voice_night")}, {"voice": 0, "voice_night": 10})
        self.hear({"op": "speech", "to": "on"})
        self.assertEqual(self.aloud(), "Отвечаю вслух")
        self.said()

        for value, said in ((1, "1 градус"), (-3, "минус 3 градуса"), (12, "12 градусов"), (0, "0 градусов"), (21.5, "21 и 5 градуса")):
            self.assertEqual(self.js(f"speech.amount({value}, 'градус', 'градуса', 'градусов')"), said)
        self.assertEqual(self.js("voice.when({ hour: 7, minute: 0, repeatDays: [5, 1, 3] }, true)"), "по понедельникам, средам и пятницам")
        self.assertEqual(self.warnings, [])

    def wait(self, ready, seconds=8):
        end = time.monotonic() + seconds
        while not ready():
            self.assertLess(time.monotonic(), end, "timed out")
            QTest.qWait(50)

    def items(self, kind):
        out, todo = [], [self.root.contentItem().parentItem() or self.root.contentItem()]
        while todo:
            i = todo.pop()
            if i.metaObject().className().startswith(kind + "_"):
                out.append(i)
            todo.extend(i.childItems())
        return out

    def messages(self):
        return self.items("Message")

    def fireworks(self):
        return self.items("Fireworks")[0]


if __name__ == "__main__":
    unittest.main()
