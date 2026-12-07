# open-cgs2, stripped down

Firmware for the **Qingping Air Monitor 2 (CGS2)** in Rust and QML, cut down from
[open-cgs2](https://github.com/kiri11/open-cgs2) to a base to build on: the screen shows one page
that says Hello world.

What is left:

- **`sensord`** reads the sensors, keeps the history on the device, feeds the watchdog and
  publishes the readings to Home Assistant over MQTT.
- **`panel`** keeps the backlight: it follows the room's light, the power key switches the screen,
  and holding the key powers the device off.
- **The screen** is a single QML page drawn by the firmware's own Qt.
- **No cloud,** ADB that accepts only your PC's key, SSH with keys only, and a fallback to the stock
  firmware after three failed boots.

## Get started

1. On the device: **Settings → About**, tap **Device Name** 7 times, then in **Developer options**
   turn on ADB. Connect it to Wi-Fi.
2. Download `cgs2` for your computer from [Releases](../../releases) and run it. It finds the device,
   asks a few questions and installs. On Windows, double-click `cgs2-windows-x86_64.exe`.
3. Restart the device when asked.

[Installing](docs/install.md) has the details, the command-line options and how to go back to
stock. [Configuration](docs/configuration.md) covers every setting, and [Hardware](docs/hardware.md)
describes the device and how open-cgs2 drives it.

Try the screen on your computer with the emulator:

```bash
python emulator/emulator.py
```

## Credits

- [ea/cgs2_decloud](https://github.com/ea/cgs2_decloud): getting a shell and taking the device off
  the cloud.
- [callumj/Qingping-Air-Monitor-2-Custom-Dash](https://github.com/callumj/Qingping-Air-Monitor-2-Custom-Dash):
  QML on the device's own Qt and EGLFS.
- Sensirion's VOC algorithm, which `sensord` implements with the stock app's tuning.

## License

[MIT](LICENSE)
