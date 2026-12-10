//! The program's own package's libraries on Android: the package is a
//! ZIP archive whose central directory holds the entries' names — and a
//! central directory is stored, never deflated (the specification says
//! so), so the names are read straight from it, with nothing but the
//! file and the offsets in it. A listing is all the plug-in host needs:
//! it does not unpack anything, the system's loader opens the entries
//! where they lie (`package!/lib/<abi>/name.so`).

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const EOCD: &[u8; 4] = b"PK\x05\x06";
const ENTRY: &[u8; 4] = b"PK\x01\x02";
/// The look-back for the end-of-central-directory record (the comment
/// after it may be up to 65535 bytes).
const EOCD_LOOK_BACK: u64 = 66_000;

/// The names of the package's files under `prefix` (`lib/arm64-v8a/`),
/// in the order the central directory holds them.
pub fn names_under(package: &Path, prefix: &str) -> Vec<String> {
    let Ok(mut file) = std::fs::File::open(package) else {
        return Vec::new();
    };
    let Ok(size) = file.seek(SeekFrom::End(0)) else {
        return Vec::new();
    };
    // The record's end, then the record itself.
    let back = EOCD_LOOK_BACK.min(size);
    let Ok(_) = file.seek(SeekFrom::End(-(back as i64))) else {
        return Vec::new();
    };
    let mut tail = vec![0u8; back as usize];
    if file.read_exact(&mut tail).is_err() {
        return Vec::new();
    };
    let Some(at) = tail
        .windows(4)
        .rposition(|w| w == EOCD.as_slice())
        .map(|p| p as usize)
    else {
        return Vec::new();
    };
    let e = at;
    // Disk numbers are 0xffff when the counts moved to ZIP64 — a phone's
    // package has neither the size nor the count that needs them.
    let entries = u16::from_le_bytes([tail[e + 10], tail[e + 11]]) as u64;
    let directory = u32::from_le_bytes([tail[e + 16], tail[e + 17], tail[e + 18], tail[e + 19]]);
    if entries == 0xffff || directory == 0xffff_ffff {
        return Vec::new();
    }
    if file.seek(SeekFrom::Start(directory as u64)).is_err() {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut header = [0u8; 46];
    for _ in 0..entries {
        if file.read_exact(&mut header).is_err() || &header[0..4] != ENTRY {
            break;
        }
        let name_len = u16::from_le_bytes([header[28], header[29]]) as usize;
        let extra_len = u16::from_le_bytes([header[30], header[31]]) as usize;
        let comment_len = u16::from_le_bytes([header[32], header[33]]) as usize;
        let mut name = vec![0u8; name_len];
        if file.read_exact(&mut name).is_err() {
            break;
        }
        if (file.seek(SeekFrom::Current((extra_len + comment_len) as i64))).is_err() {
            break;
        }
        let Ok(name) = String::from_utf8(name) else {
            continue;
        };
        if let Some(rest) = name.strip_prefix(prefix) {
            out.push(rest.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    #[test]
    fn lists_the_libraries() {
        let dir = std::env::temp_dir().join(format!("bananav-ofx-package-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("package.apk");
        let mut zip = bv_zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        zip.add_deflated("classes.dex", b"dex").unwrap();
        let mut lib = Cursor::new(vec![1u8; 16]);
        zip.add_stored("lib/arm64-v8a/libsample.so", &mut lib, 16, &mut |_| {})
            .unwrap();
        zip.add_deflated("resources.arsc", b"res").unwrap();
        zip.finish().unwrap();
        let names = super::names_under(&path, "lib/arm64-v8a/");
        assert_eq!(names, vec!["libsample.so".to_string()]);
        // Another ABI's folder: nothing under this one.
        let mut zip = bv_zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let mut other = Cursor::new(vec![2u8; 16]);
        zip.add_stored("lib/x86_64/libother.so", &mut other, 16, &mut |_| {})
            .unwrap();
        zip.finish().unwrap();
        let names = super::names_under(&path, "lib/arm64-v8a/");
        assert!(names.is_empty(), "{names:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
