//! The step-by-step setup: find a device, then install, change settings, read logs or uninstall.
use crate::device::{self, Device};
use crate::{Bundle, Options};
use dialoguer::{Confirm, Input, Password, Select};
use serde_json::{json, Value};

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn ask(prompt: &str, default: &str) -> Result<String, String> {
    Input::<String>::new().with_prompt(prompt).default(default.into()).allow_empty(true).interact_text().map_err(err)
}

fn yes(prompt: &str, default: bool) -> Result<bool, String> {
    Confirm::new().with_prompt(prompt).default(default).interact().map_err(err)
}

fn pick_device() -> Result<Device, String> {
    println!("Looking for devices with ADB on USB and on this network…");
    let usb = device::usb_serials();
    let mut found: Vec<String> = usb.iter().cloned().chain(device::scan()).collect();
    let mut labels: Vec<String> = found.iter().map(|h| if usb.contains(h) { format!("{h} (USB)") } else { h.clone() }).collect();
    labels.push("Another address…".into());
    let i = Select::new().with_prompt("Which CGS2?").items(&labels).default(0).interact().map_err(err)?;
    if i == found.len() {
        found.push(ask("IP address (shown in Settings → Wi-Fi on the device)", "")?);
    }
    let d = Device::connect(&found[i])?;
    if usb.contains(&found[i]) { wifi(d) } else { Ok(d) }
}

/// Offers to put a device on USB on Wi-Fi, and then to go on over Wi-Fi.
fn wifi(mut d: Device) -> Result<Device, String> {
    let ip = match crate::wifi_address(&mut d) {
        Some(ip) => ip,
        None if !yes("This CGS2 is not on Wi-Fi. Join a network now?", true)? => return Ok(d),
        None => {
            let mut names = crate::wifi_networks(&mut d);
            names.push("Another network…".into());
            let i = Select::new().with_prompt("Network").items(&names).default(0).interact().map_err(err)?;
            let ssid = if i == names.len() - 1 { ask("Network name", "")? } else { names[i].clone() };
            let password = Password::new().with_prompt("Password (empty for an open network)").allow_empty_password(true).interact().map_err(err)?;
            crate::join_wifi(&mut d, &ssid, &password)?;
            println!("Waiting for an address…");
            let ip = (0..30).find_map(|_| {
                std::thread::sleep(std::time::Duration::from_secs(2));
                crate::wifi_address(&mut d)
            });
            ip.ok_or(format!("no address on {ssid:?} after a minute; check the password and run the setup again"))?
        }
    };
    match yes(&format!("On Wi-Fi at {ip}. Go on over Wi-Fi, so the USB cable can come out?"), false)? {
        true => Device::connect(&ip),
        false => Ok(d),
    }
}

/// Asks for the settings, starting from `current`: what sensord needs to publish the readings.
pub fn config(current: &Value) -> Result<Value, String> {
    let mut c = current.clone();
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    c["device"]["name"] = json!(ask("Name of this device (its room)", c["device"]["name"].as_str().unwrap_or("CGS2"))?);
    let area = ask("Home Assistant area (optional)", &s(&c["device"]["area"]))?;
    c["device"]["area"] = if area.is_empty() { Value::Null } else { json!(area) };
    let broker = ask("MQTT broker for the readings (empty to skip)", &s(&c["mqtt"]["host"]))?;
    if broker.is_empty() {
        c["mqtt"] = Value::Null;
    } else {
        c["mqtt"]["host"] = json!(broker);
        c["mqtt"]["username"] = json!(ask("MQTT username", &s(&c["mqtt"]["username"]))?);
        if c["mqtt"]["password"].is_null() || !yes("Keep the current MQTT password?", true)? {
            c["mqtt"]["password"] = json!(Password::new().with_prompt("MQTT password").allow_empty_password(true).interact().map_err(err)?);
        }
    }
    Ok(c)
}

pub fn run() -> Result<(), String> {
    println!("open-cgs2 setup {}\n", crate::VERSION);
    println!("On the device: Settings → About → tap Device Name 7 times → Developer options → turn on ADB.\n");
    let mut d = pick_device()?;
    crate::status(&mut d)?;
    let actions = ["Install or reinstall", "Update the device files", "Change settings", "Show logs", "Uninstall"];
    match Select::new().with_prompt("What now?").items(&actions).default(0).interact().map_err(err)? {
        0 => {
            let bundle = Bundle::load(None)?;
            let current = crate::device_config(&mut d);
            let config = if current.as_object().is_some_and(|o| !o.is_empty()) && yes("Keep the device's current settings?", true)? {
                None
            } else {
                Some(config(&current)?)
            };
            let read_only = crate::Layout::detect(&mut d)?.read_only;
            let lan_only = !read_only && yes("LAN only (no internet for the device)?", false)?;
            let open_adb = read_only || !yes("Let ADB accept only this PC from now on?", true)?;
            let ssh = std::env::home_dir().map(|h| h.join(".ssh")).and_then(|dir| {
                ["id_ecdsa.pub", "id_rsa.pub"].iter().map(|f| dir.join(f)).find(|p| p.exists())
            });
            let ssh_key = match ssh {
                Some(p) if yes(&format!("Allow SSH logins with {}?", p.display()), true)? => std::fs::read_to_string(p).ok(),
                _ => None,
            };
            crate::install(&mut d, &bundle, &Options { config, lan_only, open_adb, ssh_key })?;
            if yes("Restart the device now?", true)? {
                let _ = d.sh("(sleep 1; reboot) >/dev/null 2>&1 &");
                println!("Restarting; open-cgs2 starts in about a minute.");
            }
            Ok(())
        }
        1 => crate::update(&mut d, &Bundle::load(None)?),
        2 => {
            let current = crate::device_config(&mut d);
            let config = config(&current)?;
            crate::push_config(&mut d, &config)
        }
        3 => crate::logs(&mut d, "panel"),
        _ => {
            if yes("Remove open-cgs2 and go back to the stock firmware?", false)? {
                let purge = yes("Also delete its settings and sensor history?", false)?;
                crate::uninstall(&mut d, purge)?;
                if yes("Restart the device now?", true)? {
                    let _ = d.sh("(sleep 1; reboot) >/dev/null 2>&1 &");
                }
            }
            Ok(())
        }
    }
}
