//! Just enough of ustar to add files to a tar: on a Mac, folders that differ only in case (Main
//! and main) would merge on the way through a disk.
use std::io;

fn octal(field: &mut [u8], value: u64) {
    let s = format!("{:0width$o}", value, width = field.len() - 1);
    field[..s.len()].copy_from_slice(s.as_bytes());
}

/// The 512-byte header of a regular file; long paths go into ustar's 155-byte prefix.
fn header(path: &str, size: u64, mode: u32) -> io::Result<[u8; 512]> {
    let too_long = || io::Error::new(io::ErrorKind::InvalidInput, format!("{path}: too long for ustar"));
    let (prefix, name) = if path.len() <= 100 {
        ("", path)
    } else {
        let cut = path[..path.len().min(156)].rfind('/').ok_or_else(too_long)?;
        (&path[..cut], &path[cut + 1..])
    };
    if name.len() > 100 || prefix.len() > 155 || name.is_empty() {
        return Err(too_long());
    }
    let mut h = [0u8; 512];
    h[..name.len()].copy_from_slice(name.as_bytes());
    octal(&mut h[100..108], mode as u64);
    octal(&mut h[108..116], 0);
    octal(&mut h[116..124], 0);
    octal(&mut h[124..136], size);
    octal(&mut h[136..148], 0);
    h[156] = b'0';
    h[257..263].copy_from_slice(b"ustar\0");
    h[263..265].copy_from_slice(b"00");
    h[345..345 + prefix.len()].copy_from_slice(prefix.as_bytes());
    h[148..156].fill(b' ');
    let sum: u32 = h.iter().map(|&b| b as u32).sum();
    let s = format!("{sum:06o}\0 ");
    h[148..156].copy_from_slice(s.as_bytes());
    Ok(h)
}

/// Where the archive's entries end: the first all-zero block, at a header's place.
fn end_of_entries(tar: &[u8]) -> usize {
    let mut at = 0;
    while at + 512 <= tar.len() {
        let h = &tar[at..at + 512];
        if h.iter().all(|&b| b == 0) {
            break;
        }
        let size = std::str::from_utf8(&h[124..136])
            .ok()
            .and_then(|s| u64::from_str_radix(s.trim_matches(|c: char| c == '\0' || c == ' '), 8).ok())
            .unwrap_or(0) as usize;
        at += 512 + size.div_ceil(512) * 512;
    }
    at.min(tar.len())
}

/// `tar` (an archive or nothing) with `files` added under `prefix`.
pub fn append(tar: &[u8], prefix: &str, files: &[crate::File]) -> io::Result<Vec<u8>> {
    let mut out = tar[..end_of_entries(tar)].to_vec();
    for (path, raw) in files {
        out.extend_from_slice(&header(&format!("{prefix}{path}"), raw.len() as u64, 0o644)?);
        out.extend_from_slice(raw);
        out.resize(out.len().div_ceil(512) * 512, 0);
    }
    out.resize(out.len() + 1024, 0);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_after_the_last_entry() {
        let one = append(&[], "./a/", &[("x.qml".into(), b"hello".to_vec())]).unwrap();
        assert_eq!(one.len(), 512 + 512 + 1024);
        let two = append(&one, "./a/", &[("y.qml".into(), vec![1; 600])]).unwrap();
        assert_eq!(two.len(), 1024 + 512 + 1024 + 1024);
        assert_eq!(&two[1024..1029], b"./a/y");
    }

    #[test]
    fn splits_long_paths_into_the_prefix() {
        let long = format!("./open-cgs2/ui/stock/{}/File.qml", "Deep".repeat(30));
        let h = header(&long, 1, 0o644).unwrap();
        assert_eq!(&h[..8], b"File.qml");
        assert!(h[345..].starts_with(b"./open-cgs2/ui/stock/Deep"));
    }
}
