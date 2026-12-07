"""Runs the screen on a PC.

    python emulator/emulator.py                  # a 720x720 window
    python emulator/emulator.py --shot screen.png

Needs Python 3 and PyQt5.
"""
import argparse
import sys
from pathlib import Path

from PyQt5.QtCore import QTimer, QUrl
from PyQt5.QtGui import QGuiApplication
from PyQt5.QtQml import QQmlApplicationEngine
from PyQt5.QtQuick import QQuickWindow  # noqa: F401, so that the root object comes back as one

MAIN = Path(__file__).resolve().parent.parent / "device/open-cgs2/ui/qml/main.qml"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--shot", help="save the screen as a PNG and exit")
    args = parser.parse_args()
    app = QGuiApplication(sys.argv[:1])
    engine = QQmlApplicationEngine()
    engine.load(QUrl.fromLocalFile(str(MAIN)))
    if not engine.rootObjects():
        sys.exit("main.qml did not load")
    if args.shot:
        window = engine.rootObjects()[0]
        QTimer.singleShot(500, lambda: (window.grabWindow().save(args.shot), app.quit()))
    sys.exit(app.exec_())


if __name__ == "__main__":
    main()
