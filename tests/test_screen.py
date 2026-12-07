"""The screen loads without QML errors and says hello."""
import os
from pathlib import Path
import unittest

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
os.environ.setdefault("QT_QUICK_BACKEND", "software")

from PyQt5.QtCore import QUrl
from PyQt5.QtGui import QGuiApplication
from PyQt5.QtQml import QQmlApplicationEngine
from PyQt5.QtQuick import QQuickItem, QQuickWindow  # noqa: F401

APP = QGuiApplication([])
MAIN = Path(__file__).resolve().parents[1] / "device/open-cgs2/ui/qml/main.qml"


class ScreenTests(unittest.TestCase):
    def test_hello_world(self):
        engine = QQmlApplicationEngine()
        warnings = []
        engine.warnings.connect(lambda ws: warnings.extend(w.toString() for w in ws))
        engine.load(QUrl.fromLocalFile(str(MAIN)))
        window = engine.rootObjects()[0]
        texts = [i.property("text") for i in window.contentItem().childItems()]
        self.assertEqual(warnings, [])
        self.assertEqual(texts, ["Hello world"])
        window.close()


if __name__ == "__main__":
    unittest.main()
