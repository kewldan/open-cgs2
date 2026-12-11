//! Our own Matter fabric, kept in /userdata/open-cgs2/plug.json (root only): a root CA, the
//! controller's key and certificate, the identity protection key, and the plug once paired.
use crate::cert::{self, Spec, NOT_BEFORE};
use crate::crypto::{hkdf, random, Key};
use crate::hci::err;
use serde_json::{json, Value};
use std::io;
use std::os::unix::fs::OpenOptionsExt;

const PATH: &str = "/userdata/open-cgs2/plug.json";

/// Where the fabric lives; PLUG_FABRIC moves it, for tests off the device.
pub fn path() -> String {
    std::env::var("PLUG_FABRIC").unwrap_or_else(|_| PATH.into())
}
const ROOT_ID: u64 = 1;
const CONTROLLER_NODE: u64 = 0x0000_0000_0001_B669;
pub const PLUG_NODE: u64 = 0x0000_0000_0000_0011;

#[derive(Clone, Default)]
pub struct Plug {
    pub node: u64,
    pub endpoint: u16,
    pub addr: String,
    pub name: String,
}

pub struct Fabric {
    pub fabric_id: u64,
    root_key: Vec<u8>,
    pub root_cert: Vec<u8>,
    controller_key: Vec<u8>,
    pub controller_noc: Vec<u8>,
    pub controller_node: u64,
    /// The epoch key the plug gets; CASE uses the operational key derived from it.
    pub ipk: [u8; 16],
    pub plug: Option<Plug>,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

impl Fabric {
    pub fn create() -> Fabric {
        let fabric_id = u64::from_le_bytes(random()) & 0x7FFF_FFFF_FFFF_FFFF | 1;
        let root = Key::generate();
        let root_id = cert::key_id(&root.public());
        let root_cert = cert::make(
            &Spec {
                serial: cert::serial(),
                issuer: vec![(20, ROOT_ID)],
                subject: vec![(20, ROOT_ID)],
                not_before: NOT_BEFORE,
                not_after: 0,
                public: root.public(),
                ca: true,
                skid: root_id,
                akid: root_id,
            },
            &root,
        );
        let controller = Key::generate();
        let mut f = Fabric {
            fabric_id,
            root_key: root.to_bytes().to_vec(),
            root_cert,
            controller_key: controller.to_bytes().to_vec(),
            controller_noc: Vec::new(),
            controller_node: CONTROLLER_NODE,
            ipk: random(),
            plug: None,
        };
        f.controller_noc = f.issue(&controller.public(), CONTROLLER_NODE);
        f
    }

    pub fn load() -> io::Result<Fabric> {
        let text = std::fs::read_to_string(path()).map_err(|_| err("no plug is paired yet: run `plug pair CODE`"))?;
        let v: Value = serde_json::from_str(&text).map_err(|e| err(e.to_string()))?;
        let b = |k: &str| v[k].as_str().and_then(unhex).ok_or_else(|| err(format!("{}: bad {k}", path())));
        let plug = v["plug"].as_object().map(|p| Plug {
            node: p["node"].as_u64().unwrap_or(PLUG_NODE),
            endpoint: p["endpoint"].as_u64().unwrap_or(1) as u16,
            addr: p["addr"].as_str().unwrap_or("").to_string(),
            name: p["name"].as_str().unwrap_or("Plug").to_string(),
        });
        Ok(Fabric {
            fabric_id: v["fabric_id"].as_u64().ok_or_else(|| err("bad fabric_id"))?,
            root_key: b("root_key")?,
            root_cert: b("root_cert")?,
            controller_key: b("controller_key")?,
            controller_noc: b("controller_noc")?,
            controller_node: v["controller_node"].as_u64().unwrap_or(CONTROLLER_NODE),
            ipk: b("ipk")?.try_into().map_err(|_| err("bad ipk"))?,
            plug,
        })
    }

    pub fn save(&self) -> io::Result<()> {
        let mut v = json!({
            "fabric_id": self.fabric_id,
            "root_key": hex(&self.root_key),
            "root_cert": hex(&self.root_cert),
            "controller_key": hex(&self.controller_key),
            "controller_noc": hex(&self.controller_noc),
            "controller_node": self.controller_node,
            "ipk": hex(&self.ipk),
        });
        if let Some(p) = &self.plug {
            v["plug"] = json!({ "node": p.node, "endpoint": p.endpoint, "addr": p.addr, "name": p.name });
        }
        let tmp = format!("{}.tmp", path());
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
        std::io::Write::write_all(&mut f, serde_json::to_string_pretty(&v).unwrap().as_bytes())?;
        drop(f);
        std::fs::rename(tmp, path())
    }

    fn root(&self) -> Key {
        Key::from_bytes(&self.root_key).expect("stored root key")
    }

    pub fn controller_key(&self) -> Key {
        Key::from_bytes(&self.controller_key).expect("stored controller key")
    }

    pub fn root_public(&self) -> [u8; 65] {
        self.root().public()
    }

    /// An operational certificate for `public` as `node`, signed by the root.
    pub fn issue(&self, public: &[u8; 65], node: u64) -> Vec<u8> {
        let root = self.root();
        cert::make(
            &Spec {
                serial: cert::serial(),
                issuer: vec![(20, ROOT_ID)],
                subject: vec![(17, node), (21, self.fabric_id)],
                not_before: NOT_BEFORE,
                not_after: 0,
                public: *public,
                ca: false,
                skid: cert::key_id(public),
                akid: cert::key_id(&root.public()),
            },
            &root,
        )
    }

    pub fn compressed_id(&self) -> [u8; 8] {
        hkdf(&self.fabric_id.to_be_bytes(), &self.root_public()[1..], b"CompressedFabric")
    }

    pub fn operational_ipk(&self) -> [u8; 16] {
        hkdf(&self.compressed_id(), &self.ipk, b"GroupKey v1.0")
    }

    /// The plug's DNS-SD instance name.
    pub fn instance(&self, node: u64) -> String {
        format!("{:016X}-{node:016X}", u64::from_be_bytes(self.compressed_id()))
    }
}
