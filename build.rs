//! Gives the Windows program file its icon. The icon (assets/bimcraft.ico, written by
//! `bimcraft --write-icons assets`) is put into a resource file, which Microsoft's linker and
//! LLVM's take as it is; with any other linker the program is built without a file icon (its
//! window still has one).
use std::path::Path;

/// One entry of a resource file: its kind, its number, its bytes.
fn entry(out: &mut Vec<u8>, kind: u16, number: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for id in [kind, number] {
        out.extend(0xFFFFu16.to_le_bytes());
        out.extend(id.to_le_bytes());
    }
    out.extend(0u32.to_le_bytes());
    out.extend(0x1010u16.to_le_bytes());
    out.extend(0x0409u16.to_le_bytes());
    out.extend([0u8; 8]);
    out.extend(data);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/bimcraft.ico");
    let var = |n: &str| std::env::var(n).unwrap_or_default();
    let takes_it = var("CARGO_CFG_TARGET_ENV") == "msvc" || var("CARGO_ENCODED_RUSTFLAGS").contains("lld");
    if var("CARGO_CFG_TARGET_OS") != "windows" || !takes_it {
        return;
    }
    let Ok(ico) = std::fs::read("assets/bimcraft.ico") else { return };
    let count = ico.get(4).copied().unwrap_or(0) as usize;
    let mut res = vec![];
    // (a resource file starts with one empty entry)
    entry(&mut res, 0, 0, &[]);
    res[16..32].fill(0);
    let mut group = ico[..6].to_vec();
    for i in 0..count {
        let e = &ico[6 + i * 16..22 + i * 16];
        let len = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
        let at = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
        entry(&mut res, 3, i as u16 + 1, &ico[at..at + len]);
        group.extend(&e[..12]);
        group.extend((i as u16 + 1).to_le_bytes());
    }
    entry(&mut res, 14, 1, &group);
    let file = Path::new(&var("OUT_DIR")).join("bimcraft.res");
    if std::fs::write(&file, res).is_ok() {
        println!("cargo:rustc-link-arg-bins={}", file.display());
    }
}
