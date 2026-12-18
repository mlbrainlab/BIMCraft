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

/// On Windows a program file cannot be replaced while a window of it is open, so a build
/// with BIMCraft running would stop with "Access is denied". Such a file can be given another
/// name, though: the open window goes on working from it and the new program takes the usual
/// name. Set-aside files nobody uses any more are cleared away on the next build.
fn step_aside(out_dir: &str) {
    if !cfg!(windows) {
        return;
    }
    // (OUT_DIR lies somewhere under <target>/<profile>/build; how deep differs between
    // versions of the build tool)
    let Some(folder) = Path::new(out_dir).ancestors().find(|a| a.file_name().is_some_and(|n| n == "build")).and_then(|b| b.parent()) else { return };
    let name = std::env::var("CARGO_PKG_NAME").unwrap_or_default();
    let aside = format!("{name}-in-use-");
    for old in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()) {
        let stale = old.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&aside)) && old.extension().is_some_and(|e| e == "exe");
        if stale {
            // (one still in use stays: this fails for it, and that is fine)
            let _ = std::fs::remove_file(&old);
        }
    }
    let program = folder.join(format!("{name}.exe"));
    let in_use = program.is_file() && std::fs::OpenOptions::new().write(true).open(&program).is_err();
    if in_use {
        for n in 1..1000 {
            let to = folder.join(format!("{aside}{n}.exe"));
            if !to.exists() {
                let _ = std::fs::rename(&program, &to);
                break;
            }
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/bimcraft.ico");
    // (run again whenever the program is about to be built again)
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=Cargo.lock");
    let var = |n: &str| std::env::var(n).unwrap_or_default();
    step_aside(&var("OUT_DIR"));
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
