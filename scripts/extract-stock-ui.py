#!/usr/bin/env python3
"""Unpacks the stock app's screen (QML, images, sounds, translations) from QingSnow2App.

The stock firmware is Qingping's, so its files stay out of this repository: this takes them from a
copy of the app pulled from your own device. Qt's rcc compiles each resource file into three
symbols, qt_resource_struct, _name and _data; the binary keeps its symbol table, so every set is
found by name and the three are matched by trying them together.

The QML names its own files by qrc:/ URLs, which cannot be loaded from a disk, so in the QML they
become URL (with --url; file:// of OUTDIR by default). main.qml is also written as StockMain.qml,
for a root that adds what the stock app's C++ gave the QML (see ui/stock/Root.qml). Some folders
differ only in case (Main and main), so for a device the files go straight into a tar (--tar, which
appends to one that exists) under --prefix rather than through a case-insensitive disk.

The screen stays in English: the translations and the language page are left out (DROP), and the
settings lose their Language entry; our pages join the main pages (PATCHES).

Usage: scripts/extract-stock-ui.py QingSnow2App OUTDIR
       scripts/extract-stock-ui.py --tar BUNDLE.tar --prefix ./open-cgs2/ui/stock/ --url URL QingSnow2App
"""
import argparse
import io
import itertools
import os
import struct
import sys
import tarfile
import zlib


def symbols(elf):
    """The addresses and file offsets of the qt_resource_* symbols, by kind."""
    shoff, = struct.unpack_from("<Q", elf, 0x28)
    shentsize, shnum = struct.unpack_from("<HH", elf, 0x3A)
    sections = [struct.unpack_from("<IIQQQQIIQQ", elf, shoff + i * shentsize) for i in range(shnum)]
    symtab = next(s for s in sections if s[1] == 2)
    strtab = sections[symtab[6]]
    found = {"struct": [], "name": [], "data": []}
    for i in range(symtab[5] // 24):
        name_off, _, _, shndx, value, _ = struct.unpack_from("<IBBHQQ", elf, symtab[4] + i * 24)
        end = elf.index(b"\0", strtab[4] + name_off)
        name = elf[strtab[4] + name_off:end].decode()
        if "qt_resource_" in name and 0 < shndx < shnum:
            section = sections[shndx]
            kind = name.rsplit("qt_resource_", 1)[1]
            if kind in found:
                found[kind].append(value - section[3] + section[4])
    return found


def files(elf, st, names, data):
    """The files of one resource set as (path, bytes); raises if the three do not belong together."""
    def name_at(o):
        n, = struct.unpack_from(">H", elf, names + o)
        return elf[names + o + 6:names + o + 6 + 2 * n].decode("utf-16-be")

    out = []

    def walk(i, path, depth):
        if depth > 32:
            raise ValueError("too deep")
        e = st + i * 22
        name_off, flags = struct.unpack_from(">IH", elf, e)
        p = f"{path}/{name_at(name_off)}" if i else ""
        if flags & 2:
            count, first = struct.unpack_from(">II", elf, e + 6)
            if count > 10000:
                raise ValueError("bad directory")
            for child in range(first, first + count):
                walk(child, p, depth + 1)
        else:
            off, = struct.unpack_from(">I", elf, e + 10)
            size, = struct.unpack_from(">I", elf, data + off)
            raw = elf[data + off + 4:data + off + 4 + size]
            if len(raw) != size:
                raise ValueError("data out of range")
            if flags & 1:
                raw = zlib.decompress(raw[4:])
            elif flags & 4:
                raise ValueError("zstd is not supported")
            out.append((p.lstrip("/"), raw))

    walk(0, "", 0)
    if not out:
        raise ValueError("empty")
    return out


def stock_files(elf):
    """Every file of every resource set in the binary, as (path, bytes)."""
    found = symbols(elf)
    used, out = set(), []
    for st, names, data in itertools.product(found["struct"], found["name"], found["data"]):
        if st in used or (names, "n") in used or (data, "d") in used:
            continue
        try:
            got = files(elf, st, names, data)
        except (ValueError, struct.error, UnicodeDecodeError, zlib.error):
            continue
        used |= {st, (names, "n"), (data, "d")}
        out += got
    return out

# Stock files not extracted: the translations, the language page and its pictures.
DROP = ("LANG_", "Modules/Language/")

# The summary's lower row: indoor humidity, CO2 and temperature, one reading a card, in place of
# the outdoor AQI, the UV index and the no-driving day (a Beijing rule).
SUMMARY_OLD = b"""                Card {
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
                }"""
SUMMARY_NEW = b"""                Card {
                    id: co2Card
                    color: airdataController.airCO2.evalutionColor
                    text: airdataController.airCO2.valueString
                    name: "CO2"
                    onClicked: openPage("qrc:/History/CO2/CO2HistoryPage.qml")
                }
                Card {
                    id: indoorCard
                    color: airdataController.airTEMP.evalutionColor
                    text: airdataController.airTEMP.valueString + "\xc2\xb0"
                    name: "Temp"
                    onClicked: openPage("qrc:/History/TEMP/TEMPHistoryPage.qml")
                }"""

# The AQI card that opens the row, which becomes humidity.
AQI_OLD = b"""                Card {
                    id: aqiCard
                    color: locationController.weatherData.aqiColor
                    text: locationController.weatherData.isValid ? locationController.weatherData.aqi : "- -"
                    onClicked: openPage("qrc:/Forecast/AQI/AQIPage.qml")
                    name: qsTr("AQI")
                }"""
AQI_NEW = b"""                Card {
                    id: humidityCard
                    color: airdataController.airHUMI.evalutionColor
                    text: airdataController.airHUMI.valueString + "%"
                    name: "Humidity"
                    onClicked: openPage("qrc:/History/HUMI/HUMIHistoryPage.qml")
                }"""

# Our pages among the stock main pages, after the readings (ui/stock/OpenCgs2/Pages).
OUR_PAGES = b"".join(b"""
                    ListElement {
                        name: "%s"
                        source: "qrc:/OpenCgs2/Pages/%s.qml"
                    }""" % (name, file) for name, file in [(b"cryptoView", b"CryptoView"), (b"ratesView", b"RatesView"),
                                       (b"githubView", b"GithubView"), (b"omniflowView", b"OmniflowView"),
                                       (b"spotifyView", b"SpotifyView"), (b"plugView", b"PlugView")])

# (file, stock text, replacement): each must match once, or the stock app has changed under us.
PATCHES = [
    ("Main/Views/Summary/SummaryView.qml", SUMMARY_OLD, SUMMARY_NEW),
    ("Main/Views/Summary/SummaryView.qml", AQI_OLD, AQI_NEW),
    ("Main/MainPage.qml",
     b"""                        source: "qrc:/Main/Views/AirDatas/AirDatasView.qml"
                    }""",
     b"""                        source: "qrc:/Main/Views/AirDatas/AirDatasView.qml"
                    }""" + OUR_PAGES),
    # The main pages sit side by side in a PathView and Qt draws them all, on screen or not: about
    # 114 draw calls a frame, 13 ms of the render thread's 16.6. Hidden while off the screen, a
    # swipe went from about 42 to 55 frames a second, and a page can stop its timers and
    # animations by its own `visible`. Each page is first drawn for 5 seconds wherever it is, so
    # that its shaders, layers and text are made at start-up and not in the swipe that first
    # brings it in (one such frame took 120 ms).
    ("Main/MainPage.qml",
     b"""                        width: view.width
                        height: view.height
                        source: model.source
""",
     b"""                        width: view.width
                        height: view.height
                        source: model.source
                        property bool drawn: false
                        visible: !drawn || (x + width > 0 && x < view.width)
                        Timer {
                            interval: 5000
                            running: loader.status === Loader.Ready
                            onTriggered: loader.drawn = true
                        }
"""),
    # The small cards under the clock centre their text on the whole card, so a wide value such as
    # "22.5°" runs into the level line on the left; centre it on the space right of the line.
    ("Main/Views/Summary/Card.qml",
     b"""    Item {
        height: 90
        width: parent.width
        anchors.centerIn: parent
        anchors.verticalCenterOffset: cardControl.itemVerticalCenterOffset""",
     b"""    Item {
        height: 90
        anchors.left: hideLevelLine ? parent.left : line.right
        anchors.leftMargin: hideLevelLine ? 0 : 4
        anchors.right: parent.right
        anchors.rightMargin: hideLevelLine ? 0 : 14
        anchors.verticalCenter: parent.verticalCenter
        anchors.verticalCenterOffset: cardControl.itemVerticalCenterOffset"""),
    ("Setting/SettingMenu.qml",
     b"""            /* \xe7\xb3\xbb\xe7\xbb\x9f\xe8\xaf\xad\xe8\xa8\x80 */
            SettingItem {
                icon: "qrc:/setting/icon/language.png"
                name: qsTr("Language")
                onClicked: gotoPage("qrc:/Modules/Language/LanguagePage.qml")
            }
""", b""),
]


def patch(path, raw):
    for name, old, new in PATCHES:
        if name == path:
            if raw.count(old) != 1:
                sys.exit(f"{path}: the stock text to patch is not there once")
            raw = raw.replace(old, new)
    return raw


def main():
    parser = argparse.ArgumentParser(description="Unpacks the stock app's screen from QingSnow2App.")
    parser.add_argument("app", help="QingSnow2App, pulled from a device")
    parser.add_argument("outdir", nargs="?", help="folder to write the files to")
    parser.add_argument("--tar", help="tar to add the files to instead of a folder")
    parser.add_argument("--prefix", default="", help="path of the files in the tar")
    parser.add_argument("--url", help="what qrc:/ becomes in the QML")
    args = parser.parse_args()
    if bool(args.tar) == bool(args.outdir):
        parser.error("give OUTDIR or --tar")
    elf = open(args.app, "rb").read()
    if elf[:4] != b"\x7fELF":
        sys.exit(f"{args.app} is not an ELF file")
    got = stock_files(elf)
    if not got:
        sys.exit("no Qt resources found")
    url = args.url or "file://" + os.path.abspath(args.outdir) + "/"
    out = []
    for path, raw in got:
        if path.startswith(DROP):
            continue
        raw = patch(path, raw)
        if path.endswith((".qml", ".js")):
            raw = raw.replace(b"qrc:/", url.encode())
        out.append((path, raw))
        if path == "main.qml":
            out.append(("StockMain.qml", raw))
    if args.tar:
        with tarfile.open(args.tar, "a" if os.path.exists(args.tar) else "w", format=tarfile.GNU_FORMAT) as tar:
            for path, raw in out:
                info = tarfile.TarInfo(args.prefix + path)
                info.size = len(raw)
                info.mode = 0o644
                tar.addfile(info, io.BytesIO(raw))
        print(f"{len(out)} files added to {args.tar}")
    else:
        for path, raw in out:
            dest = os.path.join(args.outdir, path)
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            with open(dest, "wb") as f:
                f.write(raw)
        print(f"{len(out)} files in {args.outdir}")


if __name__ == "__main__":
    main()
