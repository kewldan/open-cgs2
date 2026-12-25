//! Where the device's files are: under / on a device, under a directory of its own for tests and
//! `panel link ROOT`, where what would act on the system is only logged.
use crate::log;
use serde_json::Value;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;

#[derive(Clone, Debug)]
pub struct Root(String);

impl Root {
    pub fn new(dir: &str) -> Root {
        Root(dir.trim_end_matches('/').to_string())
    }

    /// Whether this is a device's own root.
    pub fn real(&self) -> bool {
        self.0.is_empty()
    }

    pub fn path(&self, absolute: &str) -> String {
        format!("{}{absolute}", self.0)
    }

    /// A file in /userdata/open-cgs2, which survives restarts.
    pub fn state(&self, name: &str) -> String {
        self.path(&format!("/userdata/open-cgs2/{name}"))
    }

    /// A file in /run/open-cgs2, which does not.
    pub fn run(&self, name: &str) -> String {
        self.path(&format!("/run/open-cgs2/{name}"))
    }

    pub fn text(&self, absolute: &str) -> Option<String> {
        std::fs::read_to_string(self.path(absolute)).ok().map(|t| t.trim().to_string())
    }

    /// Runs a command that acts on the device.
    pub fn system(&self, cmd: &[&str]) {
        log(format!("link: {}", cmd.join(" ")));
        if self.real() {
            if let Err(e) = Command::new(cmd[0]).args(&cmd[1..]).status() {
                log(format!("{}: {e}", cmd[0]));
            }
        }
    }
}

pub fn read_json(path: &str) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// Writes through a temporary file, on the flash before it returns: /userdata has no journal.
pub fn persist(path: &str, text: &[u8], mode: u32) -> std::io::Result<()> {
    let tmp = format!("{path}.tmp");
    // The mode is only given to a file that is made here.
    let _ = std::fs::remove_file(&tmp);
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(mode).open(&tmp)?;
    f.write_all(text)?;
    f.sync_all()?;
    std::fs::rename(&tmp, path)?;
    match Path::new(path).parent() {
        Some(dir) => std::fs::File::open(dir)?.sync_all(),
        None => Ok(()),
    }
}
