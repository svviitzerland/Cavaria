//! Gives the Windows build its icon and version details, so the single `.exe` looks like a game
//! in Explorer and the taskbar. Other systems need nothing here.
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=docs/img/logo");
    println!("cargo:rerun-if-env-changed=CAVARIA_VERSION");
    let version = std::env::var("CAVARIA_VERSION").ok().filter(|v| !v.is_empty());
    let version = version.unwrap_or_else(|| std::env::var("CARGO_PKG_VERSION").unwrap_or_default());
    let version = version.trim_start_matches('v');
    // What servers and players tell each other (src/net).
    println!("cargo:rustc-env=CAVARIA_IS={version}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let ico = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("cavaria.ico");
    std::fs::write(&ico, icon()).expect("write icon");
    resources(&ico, version);
}

/// The logo icon drawn for the site, packed as a PNG-in-ICO file (Windows Vista and later).
fn icon() -> Vec<u8> {
    const SIZES: [u8; 5] = [16, 32, 64, 128, 0];
    let pngs: Vec<Vec<u8>> = SIZES
        .iter()
        .map(|&n| {
            // 0 stands for 256 in the one-byte size fields.
            let side = if n == 0 { 256 } else { u32::from(n) };
            let p = Path::new("docs/img/logo").join(format!("cavaria-icon-{side}.png"));
            std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        })
        .collect();
    let mut f = vec![0, 0, 1, 0];
    f.extend_from_slice(&(SIZES.len() as u16).to_le_bytes());
    let mut at = 6 + 16 * SIZES.len();
    for (&side, png) in SIZES.iter().zip(&pngs) {
        f.extend_from_slice(&[side, side, 0, 0]);
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&32u16.to_le_bytes());
        f.extend_from_slice(&(png.len() as u32).to_le_bytes());
        f.extend_from_slice(&(at as u32).to_le_bytes());
        at += png.len();
    }
    for png in &pngs {
        f.extend_from_slice(png);
    }
    f
}

/// `0.1.0-alpha.3` as the four numbers Windows shows: 0.1.0.3.
fn numbers(v: &str) -> u64 {
    let (core, pre) = v.split_once('-').unwrap_or((v, ""));
    let mut n = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    let build = pre.rsplit('.').next().and_then(|p| p.parse::<u64>().ok()).unwrap_or(0);
    let (a, b, c) = (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0));
    (a << 48) | (b << 32) | (c << 16) | build
}

/// The resource compiler comes with Windows' own tools, so this runs on a Windows machine only.
#[cfg(windows)]
fn resources(ico: &Path, version: &str) {
    use winresource::{VersionInfo, WindowsResource};
    let mut res = WindowsResource::new();
    res.set_icon(&ico.to_string_lossy())
        .set("ProductName", "Cavaria")
        .set("FileDescription", "Cavaria")
        .set("OriginalFilename", "Cavaria.exe")
        .set("ProductVersion", version)
        .set("FileVersion", version)
        .set_version_info(VersionInfo::PRODUCTVERSION, numbers(version))
        .set_version_info(VersionInfo::FILEVERSION, numbers(version));
    if let Err(e) = res.compile() {
        println!("cargo:warning=no Windows icon: {e}");
    }
}

#[cfg(not(windows))]
fn resources(_: &Path, version: &str) {
    let v = numbers(version);
    println!("cargo:warning=built off Windows, so the exe has no icon or version ({v:#x})");
}
