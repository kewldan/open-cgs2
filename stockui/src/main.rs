//! stockui QingSnow2App OUTDIR [--url URL]
//! stockui QingSnow2App --tar BUNDLE.tar --prefix ./open-cgs2/ui/stock/ --url URL
//!
//! Unpacks the stock app's screen into OUTDIR (the device's updater, from the app on the device),
//! or adds it to a tar (scripts/bundle.sh, from a copy pulled from a device). qrc:/ becomes URL,
//! file:// of OUTDIR by default.
use std::path::Path;
use std::process::exit;

fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("stockui: {msg}");
    exit(1)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut app, mut outdir, mut tar, mut prefix, mut url) = (None, None, None, String::new(), None);
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| fail(format!("{a} needs a value")));
        match a.as_str() {
            "--tar" => tar = Some(value()),
            "--prefix" => prefix = value(),
            "--url" => url = Some(value()),
            _ if a.starts_with("--") => fail(format!("unknown option {a}")),
            _ if app.is_none() => app = Some(a),
            _ if outdir.is_none() => outdir = Some(a),
            _ => fail("too many arguments"),
        }
    }
    let Some(app) = app else { fail("usage: stockui QingSnow2App (OUTDIR | --tar BUNDLE.tar --prefix P) [--url URL]") };
    if tar.is_some() == outdir.is_some() {
        fail("give OUTDIR or --tar");
    }
    let elf = std::fs::read(&app).unwrap_or_else(|e| fail(format!("{app}: {e}")));
    let url = url.unwrap_or_else(|| {
        let Some(dir) = outdir.as_deref() else { fail("--tar needs --url") };
        format!("file://{}/", std::path::absolute(dir).unwrap_or_else(|e| fail(e)).display())
    });
    let files = stockui::screen_files(&elf, &url).unwrap_or_else(|e| fail(e));
    if let Some(tar) = tar {
        let old = if Path::new(&tar).exists() { std::fs::read(&tar).unwrap_or_else(|e| fail(e)) } else { Vec::new() };
        let new = stockui::tar::append(&old, &prefix, &files).unwrap_or_else(|e| fail(e));
        std::fs::write(&tar, new).unwrap_or_else(|e| fail(format!("{tar}: {e}")));
        println!("{} files added to {tar}", files.len());
    } else {
        let out = Path::new(outdir.as_deref().unwrap());
        for (path, raw) in &files {
            let dest = out.join(path);
            if let Some(dir) = dest.parent() {
                std::fs::create_dir_all(dir).unwrap_or_else(|e| fail(format!("{}: {e}", dir.display())));
            }
            std::fs::write(&dest, raw).unwrap_or_else(|e| fail(format!("{}: {e}", dest.display())));
        }
        println!("{} files in {}", files.len(), out.display());
    }
}
