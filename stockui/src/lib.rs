//! Unpacks the stock app's screen (QML, images, sounds) from QingSnow2App.
//!
//! The stock firmware is Qingping's, so its files stay out of this repository: they come from the
//! app on the device itself, or from a copy of it pulled from one. Qt's rcc compiles each resource
//! file into three symbols, qt_resource_struct, _name and _data; the binary keeps its symbol
//! table, so every set is found by name and the three are matched by trying them together.
//!
//! The QML names its own files by qrc:/ URLs, which cannot be loaded from a disk, so in the QML
//! they become a file:// URL. main.qml is also written as StockMain.qml, for a root that adds what
//! the stock app's C++ gave the QML (see ui/stock/Root.qml). The screen stays in English: the
//! translations and the language page are left out, and some stock text is patched (patches.rs).

mod patches;
pub mod tar;

pub use patches::{DROP, KEEP, PATCHES};

/// A file of the screen: its path below the screen's folder and its bytes.
pub type File = (String, Vec<u8>);

fn u16_le(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}

fn u32_le(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

fn u64_le(b: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?))
}

fn u16_be(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(o..o + 2)?.try_into().ok()?))
}

fn u32_be(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

/// The file offsets of the qt_resource_struct, _name and _data symbols of a 64-bit ELF.
#[derive(Default, Debug)]
struct Symbols {
    structs: Vec<usize>,
    names: Vec<usize>,
    datas: Vec<usize>,
}

struct Section {
    kind: u32,
    addr: u64,
    offset: u64,
    size: u64,
    link: u32,
}

fn symbols(elf: &[u8]) -> Option<Symbols> {
    let shoff = u64_le(elf, 0x28)? as usize;
    let shentsize = u16_le(elf, 0x3A)? as usize;
    let shnum = u16_le(elf, 0x3C)? as usize;
    let sections: Vec<Section> = (0..shnum)
        .map(|i| {
            let s = shoff + i * shentsize;
            Some(Section {
                kind: u32_le(elf, s + 4)?,
                addr: u64_le(elf, s + 16)?,
                offset: u64_le(elf, s + 24)?,
                size: u64_le(elf, s + 32)?,
                link: u32_le(elf, s + 40)?,
            })
        })
        .collect::<Option<_>>()?;
    let symtab = sections.iter().find(|s| s.kind == 2)?;
    let strtab = sections.get(symtab.link as usize)?;
    let mut found = Symbols::default();
    for i in 0..symtab.size as usize / 24 {
        let e = symtab.offset as usize + i * 24;
        let name_off = u32_le(elf, e)? as usize;
        let shndx = u16_le(elf, e + 6)? as usize;
        let value = u64_le(elf, e + 8)?;
        let start = strtab.offset as usize + name_off;
        let len = elf.get(start..)?.iter().position(|&c| c == 0)?;
        let Ok(name) = std::str::from_utf8(&elf[start..start + len]) else { continue };
        let Some((_, kind)) = name.rsplit_once("qt_resource_") else { continue };
        if shndx == 0 || shndx >= shnum {
            continue;
        }
        let section = &sections[shndx];
        let Some(at) = (value + section.offset).checked_sub(section.addr) else { continue };
        match kind {
            "struct" => found.structs.push(at as usize),
            "name" => found.names.push(at as usize),
            "data" => found.datas.push(at as usize),
            _ => {}
        }
    }
    Some(found)
}

/// The files of one resource set; None when the three do not belong together.
fn resource_set(elf: &[u8], st: usize, names: usize, data: usize) -> Option<Vec<File>> {
    fn name_at(elf: &[u8], names: usize, o: usize) -> Option<String> {
        let n = u16_be(elf, names + o)? as usize;
        let raw = elf.get(names + o + 6..names + o + 6 + 2 * n)?;
        let units: Vec<u16> = raw.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        String::from_utf16(&units).ok()
    }

    fn walk(elf: &[u8], st: usize, names: usize, data: usize, i: usize, path: &str, depth: u32, out: &mut Vec<File>) -> Option<()> {
        if depth > 32 {
            return None;
        }
        let e = st + i * 22;
        let name_off = u32_be(elf, e)? as usize;
        let flags = u16_be(elf, e + 4)?;
        let p = if i == 0 { String::new() } else { format!("{path}/{}", name_at(elf, names, name_off)?) };
        if flags & 2 != 0 {
            let count = u32_be(elf, e + 6)? as usize;
            let first = u32_be(elf, e + 10)? as usize;
            if count > 10000 {
                return None;
            }
            for child in first..first + count {
                walk(elf, st, names, data, child, &p, depth + 1, out)?;
            }
        } else {
            let off = u32_be(elf, e + 10)? as usize;
            let size = u32_be(elf, data + off)? as usize;
            let raw = elf.get(data + off + 4..data + off + 4 + size)?;
            let raw = if flags & 1 != 0 {
                miniz_oxide::inflate::decompress_to_vec_zlib(raw.get(4..)?).ok()?
            } else if flags & 4 != 0 {
                return None; // zstd
            } else {
                raw.to_vec()
            };
            out.push((p.trim_start_matches('/').to_string(), raw));
        }
        Some(())
    }

    let mut out = Vec::new();
    walk(elf, st, names, data, 0, "", 0, &mut out)?;
    (!out.is_empty()).then_some(out)
}

/// Every file of every resource set in the binary.
pub fn stock_files(elf: &[u8]) -> Result<Vec<File>, String> {
    if elf.get(..4) != Some(b"\x7fELF".as_slice()) {
        return Err("not an ELF file".into());
    }
    let found = symbols(elf).ok_or("no symbol table")?;
    let (mut used_st, mut used_n, mut used_d) = (Vec::new(), Vec::new(), Vec::new());
    let mut out = Vec::new();
    for &st in &found.structs {
        for &n in &found.names {
            for &d in &found.datas {
                if used_st.contains(&st) || used_n.contains(&n) || used_d.contains(&d) {
                    continue;
                }
                if let Some(got) = resource_set(elf, st, n, d) {
                    used_st.push(st);
                    used_n.push(n);
                    used_d.push(d);
                    out.extend(got);
                }
            }
        }
    }
    if out.is_empty() {
        return Err("no Qt resources found".into());
    }
    Ok(out)
}

fn replace_once(raw: &[u8], old: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    let mut at = raw.windows(old.len()).enumerate().filter(|(_, w)| *w == old).map(|(i, _)| i);
    let first = at.next()?;
    if at.next().is_some() {
        return None;
    }
    Some([&raw[..first], new, &raw[first + old.len()..]].concat())
}

fn replace_all(raw: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i..].starts_with(old) {
            out.extend_from_slice(new);
            i += old.len();
        } else {
            out.push(raw[i]);
            i += 1;
        }
    }
    out
}

/// The stock screen as open-cgs2 shows it: without DROP, patched, with qrc:/ turned into `url`.
pub fn screen_files(elf: &[u8], url: &str) -> Result<Vec<File>, String> {
    let mut out = Vec::new();
    for (path, mut raw) in stock_files(elf)? {
        if DROP.iter().any(|d| path.starts_with(d)) && !KEEP.contains(&path.as_str()) {
            continue;
        }
        for (file, old, new) in PATCHES {
            if *file == path {
                raw = replace_once(&raw, old.as_bytes(), new.as_bytes())
                    .ok_or_else(|| format!("{path}: the stock text to patch is not there once"))?;
            }
        }
        if path.ends_with(".qml") || path.ends_with(".js") {
            raw = replace_all(&raw, b"qrc:/", url.as_bytes());
        }
        if path == "main.qml" {
            out.push(("StockMain.qml".to_string(), raw.clone()));
        }
        out.push((path, raw));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_only_a_single_match() {
        assert_eq!(replace_once(b"a-b-c", b"b", b"X").unwrap(), b"a-X-c");
        assert!(replace_once(b"a-b-b", b"b", b"X").is_none());
        assert!(replace_once(b"a-c", b"b", b"X").is_none());
        assert_eq!(replace_all(b"qrc:/a qrc:/b", b"qrc:/", b"file:///s/"), b"file:///s/a file:///s/b");
    }

    #[test]
    fn every_patch_names_a_screen_file() {
        for (file, old, new) in PATCHES {
            assert!(file.ends_with(".qml"), "{file}");
            assert_ne!(old, new);
        }
    }

    #[test]
    fn refuses_what_is_not_elf() {
        assert!(stock_files(b"#!/bin/sh\n").is_err());
    }
}
