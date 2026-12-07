"""The screen and every kit item load without QML errors."""
import os
from pathlib import Path
import unittest

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
os.environ.setdefault("QT_QUICK_BACKEND", "software")
os.environ.setdefault("QML_XHR_ALLOW_FILE_READ", "1")

from PyQt5.QtCore import QUrl
from PyQt5.QtGui import QGuiApplication
from PyQt5.QtQml import QQmlApplicationEngine, QQmlComponent
from PyQt5.QtQuick import QQuickWindow  # noqa: F401, so that the root object comes back as one
from PyQt5.QtTest import QTest

APP = QGuiApplication([])
QML = Path(__file__).resolve().parents[1] / "device/open-cgs2/ui/qml"
# Off a device its fonts and readings are missing, and that is expected.
EXPECTED = ("FontLoader", "XMLHttpRequest")


class ScreenTests(unittest.TestCase):
    def setUp(self):
        self.engine = QQmlApplicationEngine()
        self.warnings = []
        self.engine.warnings.connect(lambda ws: self.warnings.extend(
            w.toString() for w in ws if not any(e in w.toString() for e in EXPECTED)))

    def test_the_demo_has_four_pages(self):
        self.engine.load(QUrl.fromLocalFile(str(QML / "main.qml")))
        window = self.engine.rootObjects()[0]
        QTest.qWait(300)
        self.assertEqual(self.warnings, [])
        pages = [c for c in window.contentItem().childItems() if c.metaObject().className().startswith("QQuickListView")][0]
        self.assertEqual(pages.property("count"), 4)
        for i in range(4):
            pages.setProperty("currentIndex", i)
            QTest.qWait(50)
        self.assertEqual(self.warnings, [])
        window.close()

    def test_every_kit_item_loads(self):
        names = [l.split()[-1][:-4] for l in (QML / "kit/qmldir").read_text().splitlines() if l and not l.startswith("singleton")]
        self.assertGreater(len(names), 10)
        for name in names:
            c = QQmlComponent(self.engine)
            c.setData(f'import QtQuick 2.14\nimport "kit"\nItem {{ width: 720; height: 720; {name} {{}} }}'.encode(),
                      QUrl.fromLocalFile(str(QML / "test.qml")))
            item = c.create()
            self.assertIsNotNone(item, f"{name}: {[e.toString() for e in c.errors()]}")
        self.assertEqual(self.warnings, [])


if __name__ == "__main__":
    unittest.main()
