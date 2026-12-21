//! Embeds `assets/novelist.ico` as the exe's icon (resource id 1). The .ico
//! becomes a compiled resource file (.res) that link.exe takes directly, so
//! there is no rc.exe and no build dependency.

use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=assets/novelist.ico");
    let ico = fs::read("assets/novelist.ico").expect("assets/novelist.ico");
    let int =
        |at: usize, n: usize| ico[at..at + n].iter().rev().fold(0, |v, &b| v << 8 | b as usize);
    // An empty first resource marks the file as a 32-bit .res.
    let mut res = Vec::new();
    entry(&mut res, 0, 0, 0, &[]);
    // The group is the .ico header with each image's file offset swapped for
    // the id of the RT_ICON resource that holds it.
    let mut group = ico[..6].to_vec();
    for i in 0..int(4, 2) {
        let (at, id) = (6 + 16 * i, i as u16 + 1);
        entry(&mut res, 3, id, 0x1010, &ico[int(at + 12, 4)..][..int(at + 8, 4)]);
        group.extend_from_slice(&ico[at..at + 12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    entry(&mut res, 14, 1, 0x1030, &group);
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("icon.res");
    fs::write(&out, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

/// Appends a resource with a numeric type and name: a 32-byte header (sizes,
/// type, name, data version, memory flags, language, version,
/// characteristics), then the data padded to 4 bytes.
fn entry(res: &mut Vec<u8>, kind: u16, name: u16, flags: u16, data: &[u8]) {
    res.extend((data.len() as u32).to_le_bytes());
    res.extend(32u32.to_le_bytes());
    [0xFFFF, kind, 0xFFFF, name, 0, 0, flags, 0, 0, 0, 0, 0]
        .iter()
        .for_each(|v: &u16| res.extend(v.to_le_bytes()));
    res.extend(data);
    res.resize(res.len().next_multiple_of(4), 0);
}
