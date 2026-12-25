#!/usr/bin/env python3
"""A CGS2 without the device: the real `panel link` on files in a temporary directory, with this
script in the place of sensord, the screen, Wi-Fi, the plug and the updater.

    python3 scripts/sim-device.py --url http://localhost:8080 --token DEVICE_TOKEN

Ctrl-C ends it; --root DIR keeps the files, and the settings with them, for the next time.
"""
import argparse
import json
import math
import os
import random
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
COLUMNS = ["temp", "humidity", "co2", "voc", "light", "pm25", "pm10"]
RINGTONES = [("0961bb77", "Beep"), ("a1b2c3d4", "Morning"), ("b2c3d4e5", "Bell"), ("c3d4e5f6", "Birds")]
NETWORKS = [("Home", -48, True), ("Home 5G", -55, True), ("Neighbour", -71, True), ("Cafe Guest", -78, False)]


class Device:
    def __init__(self, root):
        self.root = Path(root)
        self.state, self.run = self.root / "userdata/open-cgs2", self.root / "run/open-cgs2"
        self.co2, self.battery, self.charging = 720.0, 84.0, True
        self.wifi = {"enabled": True, "state": "COMPLETED", "ssid": "Home", "ip": "192.168.1.50", "rssi": -48, "secure": True,
                     "networks": [], "saved": ["Home"], "busy": None, "event": None}
        self.wifi_done = None
        self.plug = {"paired": True, "name": "Desk lamp", "online": True, "on": True, "volts": 229.0, "amps": 0.19, "watts": 42.0}
        self.plug_done = None
        self.update_at = None
        self.seen_cmd = 0
        self.lit = 500

    def write(self, path, value, text=False):
        path = Path(path)
        path.parent.mkdir(parents=True, exist_ok=True)
        tmp = path.with_name(path.name + ".sim")
        tmp.write_text(value if text else json.dumps(value))
        tmp.replace(path)

    def once(self, path, value, text=False):
        if not path.exists():
            self.write(path, value, text)

    def prepare(self, url, token):
        shutil.rmtree(self.run, ignore_errors=True)
        r, s = self.root, self.state
        for path, text in {
            "etc/timezone": "Europe/Moscow\n", "opt/open-cgs2/VERSION": "personal-sim\n", "qingping/etc/os-release": "CLEARGRASS_VERSION=4.5.6_0181\n",
            "proc/sys/kernel/osrelease": "4.19.111\n", "sys/class/backlight/backlight/brightness": "500\n",
        }.items():
            self.once(r / path, text, True)
        (r / "userdata/etc").mkdir(parents=True, exist_ok=True)
        self.write(r / "qingping/data/resources/ringtones.json", {"data": [{"key": k, "name_en": n} for k, n in RINGTONES]})
        self.write(s / "server.json", {"url": url, "token": token})
        self.once(s / "config.json", {
            "device": {"name": "CGS2", "area": "Office"}, "units": {"temperature": "C", "clock": "24h"},
            "mqtt": {"host": "homeassistant.local", "username": "cgs2", "password": "simulated-password"}})
        self.once(s / "alarms.json", [
            {"alarmId": 1, "hour": 7, "minute": 30, "displayTime": "07:30", "repeatDays": [1, 2, 3, 4, 5], "onoff": True, "delay": True, "ringtoneKey": "0961bb77"},
            {"alarmId": 2, "hour": 10, "minute": 0, "displayTime": "10:00", "repeatDays": [6, 7], "onoff": False, "delay": True, "ringtoneKey": "c3d4e5f6"}])
        self.once(s / "portfolio.json", {"BTC": {"amount": 0.05, "cost": 2400}, "ETH": 1.2})
        self.once(s / "github.json", {"user": "octocat", "token": "ghp_simulated", "repos": ["hello-world"]})
        self.once(s / "fetch.json", {"omniflow_ready": {"url": "https://example.com/readyz", "every": 60},
                                     "remnawave": {"url": "https://example.com/api/system/stats", "headers": {"Authorization": "Bearer simulated-token"}, "every": 60}})
        now = time.strftime("%F %T")
        for name in ("supervisor", "sensord", "panel", "screen", "plug", "bt"):
            self.once(s / f"{name}.log", "".join(f"{now} {name}: line {i} of a simulated log\n" for i in range(1, 301)), True)
        self.history()

    def reading(self, t):
        """What the sensors would say at `t`, the same each time but for the noise."""
        hour = (t / 3600 + 3) % 24
        awake = max(0.0, math.sin((hour - 7) / 17 * math.pi)) if hour > 7 else 0.0
        slow = math.sin(t / 86400 * 0.9)
        return {"temp": 21.6 + 1.8 * awake + 0.7 * slow, "humidity": 41 - 5 * awake + 6 * math.sin(t / 86400 * 0.4),
                "co2": 480 + 620 * awake + 90 * slow, "voc": 70 + 70 * awake + 25 * slow, "light": 320 * awake,
                "pm25": 6 + 4 * abs(slow) + 3 * awake, "pm10": 9 + 6 * abs(slow) + 4 * awake}

    def history(self):
        rng = random.Random(1)
        head = "time,rows," + ",".join(f"{c},{c}_min,{c}_max" for c in COLUMNS)
        years = {}
        hour = int(time.time()) // 3600 * 3600
        for t in range(hour - 40 * 86400, hour, 3600):
            r = self.reading(t)
            cells = []
            for c in COLUMNS:
                # The particulate sensor is off at night, which leaves gaps.
                if c.startswith("pm") and ((t / 3600 + 3) % 24 >= 22 or (t / 3600 + 3) % 24 < 8):
                    cells += ["", "", ""]
                    continue
                v = max(0.0, r[c] * rng.uniform(0.95, 1.05))
                cells += [f"{v:.2f}", f"{v * 0.96:.2f}", f"{v * 1.05:.2f}"]
            years.setdefault(time.gmtime(t).tm_year, [head]).append(f"{t},60," + ",".join(cells))
        for year, lines in years.items():
            self.write(self.state / f"hourly/{year}.csv", "\n".join(lines) + "\n", True)

    def sensors(self):
        r = self.reading(time.time())
        self.co2 += (r["co2"] - self.co2) * 0.02 + random.uniform(-6, 6)
        self.battery = min(100.0, self.battery + 0.02) if self.charging else max(5.0, self.battery - 0.02)
        self.write(self.run / "sensors", {
            "temperature": round(r["temp"] + random.uniform(-0.1, 0.1), 1), "humidity": round(r["humidity"] + random.uniform(-0.3, 0.3), 1),
            "co2": round(self.co2), "tvoc": round(r["voc"] + random.uniform(-2, 2)), "illuminance": max(0, round(r["light"] + random.uniform(-4, 4))),
            "pm25": max(0, round(r["pm25"] + random.uniform(-1, 1))), "pm10": max(0, round(r["pm10"] + random.uniform(-1, 1))),
            "noise": round(38 + random.uniform(-3, 9)), "battery": round(self.battery), "charging": self.charging})
        up = time.monotonic()
        self.write(self.root / "proc/uptime", f"{up:.2f} 0\n", True)
        self.write(self.root / "proc/loadavg", f"{random.uniform(0.3, 0.7):.2f} 0.40 0.35 1/120 999\n", True)
        self.write(self.root / "proc/meminfo", f"MemTotal: 476160 kB\nMemFree: 90000 kB\nMemAvailable: {random.randint(340, 365) * 1024} kB\n", True)
        self.write(self.root / "sys/class/thermal/thermal_zone0/temp", f"{random.randint(47000, 51000)}\n", True)

    def load(self, path):
        try:
            return json.loads(path.read_text())
        except (OSError, ValueError):
            return None

    def command(self, name):
        """A command file, which its reader takes away."""
        path = self.run / name
        try:
            text = path.read_text()
        except OSError:
            return None
        path.unlink()
        return text

    def screen(self):
        """What the screen does: the alarms are its own, and it hears of the rest through ui-sync."""
        for c in self.load(self.run / "alarm-cmd") or []:
            if c["op"] == "replace" and c["n"] > self.seen_cmd:
                self.seen_cmd = c["n"]
                alarms = [{**a, "ringtoneKey": a["ringtoneKey"] or RINGTONES[0][0]} for a in c["alarms"]]
                self.write(self.state / "alarms.json", alarms)
                self.write(self.run / "alarm-ack", {"n": c["n"], "alarms": alarms})
                print(f"screen: {len(alarms)} alarms", flush=True)
        light = self.root / "sys/class/backlight/backlight/brightness"
        if (self.run / "wake").exists():
            (self.run / "wake").unlink()
            self.write(light, "500\n", True)
        prefs = self.load(self.state / "screen.json")
        if prefs and prefs.get("auto") is False and prefs.get("level") != self.lit and light.read_text().strip() != "0":
            self.lit = prefs["level"]
            self.write(light, f"{self.lit}\n", True)
        sync = self.load(self.run / "ui-sync") or {}
        for c in sync.get("cmds", []):
            if c["n"] > self.seen_ui:
                print("screen:", json.dumps({k: v for k, v in c.items() if k != "n"}, ensure_ascii=False), flush=True)
        for name, n in sync.get("docs", {}).items():
            if n > self.seen_ui:
                print(f"screen: reads {name} again", flush=True)
        self.seen_ui = max([self.seen_ui, *(c["n"] for c in sync.get("cmds", [])), *sync.get("docs", {}).values()])

    seen_ui = 0

    def event(self, kind, ssid):
        self.wifi["event"] = {"kind": kind, "ssid": ssid, "n": (self.wifi["event"] or {"n": 0})["n"] + 1}

    def wireless(self):
        w, now = self.wifi, time.monotonic()
        text = self.command("wifi-cmd") if not self.wifi_done else None
        if text:
            c = json.loads(text)
            if c["op"] in ("connect", "select"):
                w["busy"], w["state"] = c["ssid"], "4WAY_HANDSHAKE"
                self.wifi_done = (now + 4, c)
            elif c["op"] == "forget":
                ok = c["ssid"] in w["saved"]
                w["saved"] = [s for s in w["saved"] if s != c["ssid"]]
                self.event("forgot" if ok else "forget-failed", c["ssid"])
        elif self.wifi_done and now >= self.wifi_done[0]:
            c, self.wifi_done = self.wifi_done[1], None
            known = {n for n, _, _ in NETWORKS}
            # "wrong" in a password is one.
            if c["ssid"] not in known:
                self.event("timeout", c["ssid"])
            elif "wrong" in c.get("psk", ""):
                self.event("password", c["ssid"])
            else:
                w["ssid"] = c["ssid"]
                w["saved"] = sorted({*w["saved"], c["ssid"]})
            w["busy"], w["state"] = None, "COMPLETED"
        w["networks"] = [{"ssid": s, "rssi": r + random.randint(-1, 1), "secure": k, "saved": s in w["saved"]} for s, r, k in NETWORKS]
        w["rssi"] = next((n["rssi"] for n in w["networks"] if n["ssid"] == w["ssid"]), -60)
        self.write(self.run / "wifi.json", w)

    def smart_plug(self):
        now = time.monotonic()
        text = self.command("plug-cmd") if not self.plug_done else None
        if text and text.startswith("pair "):
            self.plug = {"paired": False, "pairing": "Looking for the plug over Bluetooth"}
            self.plug_done = now + 5
        elif text == "unpair":
            self.plug = {"paired": False}
        elif text in ("on", "off", "toggle") and self.plug.get("paired"):
            self.plug["on"] = text == "on" if text != "toggle" else not self.plug["on"]
        elif self.plug_done and now >= self.plug_done:
            self.plug_done = None
            self.plug = {"paired": True, "name": "New plug", "online": True, "on": False}
        if self.plug.get("paired"):
            watts = round(random.uniform(40, 44), 1) if self.plug["on"] else 0.0
            self.plug.update(volts=round(random.uniform(227, 231), 1), watts=watts, amps=round(watts / 229, 2))
        self.write(self.run / "plug.json", self.plug)

    def updates(self):
        now = time.monotonic()
        if self.update_at is None and (self.run / "update-now").exists():
            (self.run / "update-now").unlink()
            self.update_at = now
        if self.update_at is None:
            return
        t = now - self.update_at
        state = "downloading" if t < 6 else "installing" if t < 9 else "restarting" if t < 11 else "done"
        self.write(self.run / "update.json", {"state": state, "version": "personal-sim-2", "from": "personal-sim",
                                              "progress": min(100, int(t * 13)) if state != "done" else 100, "at": int(time.time())})
        if state == "done":
            self.update_at = None

    def round(self, n):
        if n % 4 == 0:
            self.sensors()
        self.screen()
        self.wireless()
        self.smart_plug()
        self.updates()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--url", default="http://localhost:8080", help="the server, with its path")
    parser.add_argument("--token", default=os.environ.get("DEVICE_TOKEN"), help="the server's DEVICE_TOKEN")
    parser.add_argument("--root", help="keep the device's files here")
    args = parser.parse_args()
    if not args.token:
        parser.error("--token or DEVICE_TOKEN is needed")
    root = Path(args.root).resolve() if args.root else Path(tempfile.mkdtemp(prefix="cgs2-sim-"))
    device = Device(root)
    device.prepare(args.url, args.token)
    for n in range(2):
        device.round(n)
    print(f"device files in {root}", flush=True)
    link = subprocess.Popen(["cargo", "run", "-q", "-p", "panel", "--", "link", root], cwd=REPO)
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
    n = 0
    try:
        while link.poll() is None:
            device.round(n)
            n += 1
            time.sleep(0.5)
        sys.exit(f"panel ended with {link.returncode}")
    except KeyboardInterrupt:
        pass
    finally:
        link.terminate()
        link.wait()
        if not args.root:
            shutil.rmtree(root, ignore_errors=True)


if __name__ == "__main__":
    main()
