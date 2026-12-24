//! Puts the app's icons in app.exe, drawn from the SVG files in `icons`, and the agent for Linux.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use resvg::{tiny_skia, usvg};
use sha2::{Digest, Sha256};

/// What Windows asks for at 100 % to 200 % scaling, and 256 for large icons in Explorer.
const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

/// Resource ids. Explorer shows the lowest one, and GPUI gives every window icon 1.
/// `crates/ui/src/window_icon.rs` picks the one that shows on the taskbar.
const ICONS: [(u16, &str); 2] = [(1, "xscode"), (2, "xscode-dark")];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=icons");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    agent(&out);
    let mut script = String::new();
    for (id, name) in ICONS {
        let ico = ico(Path::new("icons")
            .join(name)
            .with_extension("svg")
            .as_path());
        fs::write(out.join(name).with_extension("ico"), ico).expect("write the icon");
        // Relative to the script, so a path never needs escaping.
        script += &format!("{id} ICON \"{name}.ico\"\n");
    }
    let rc = out.join("icons.rc");
    fs::write(&rc, script).expect("write the resource script");
    embed_resource::compile_for(rc, ["app"], embed_resource::ParamsIncludeDirs([&out]))
        .manifest_required()
        .expect("compile the icons into a resource");
}

const AGENT_TARGET: &str = "x86_64-unknown-linux-musl";

/// Builds the agent, for `src/agent.rs` to put in the app. Always as a release, which is small, also
/// in a debug build of the app.
fn agent(out: &Path) {
    // A folder of its own: the cargo that runs this has locked the usual one.
    let target = out.join("agent-target");
    let mut cargo = Command::new(env::var_os("CARGO").expect("cargo sets CARGO"));
    cargo
        .args(["build", "--release", "--locked", "--package", "agent"])
        .args(["--target", AGENT_TARGET])
        .arg("--target-dir")
        .arg(&target)
        .env("CARGO_PROFILE_RELEASE_STRIP", "symbols")
        // These are for the app: flags for Windows, and Clippy in place of the compiler.
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTC_WORKSPACE_WRAPPER");
    let status = cargo.status().expect("run cargo");
    assert!(status.success(), "the agent does not build: {status}");

    let built = target.join(AGENT_TARGET).join("release");
    let program = fs::read(built.join("agent")).expect("read the agent");
    fs::write(out.join("agent"), &program).expect("write the agent");
    // Another build is another agent, also while the version stays the same.
    let hash = Sha256::digest(&program);
    let hash: String = hash[..6].iter().map(|byte| format!("{byte:02x}")).collect();
    let version = env::var("CARGO_PKG_VERSION").expect("cargo sets CARGO_PKG_VERSION");
    println!("cargo::rustc-env=AGENT_ID={version}-{hash}");

    // What it was made of: the files that the compiler names, and what cargo itself reads.
    let sources =
        fs::read_to_string(built.join("agent.d")).expect("read what the agent is made of");
    let (_, sources) = sources.split_once(": ").expect("a list after the program");
    // A space in a path has a backslash before it.
    for source in sources.trim_end().replace("\\ ", "\0").split(' ') {
        let source = PathBuf::from(source.replace('\0', " "));
        println!("cargo::rerun-if-changed={}", source.display());
        let manifest = source.ancestors().map(|folder| folder.join("Cargo.toml"));
        if let Some(manifest) = manifest.into_iter().find(|file| file.exists()) {
            println!("cargo::rerun-if-changed={}", manifest.display());
        }
    }
    for file in [
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
        ".cargo/config.toml",
    ] {
        println!("cargo::rerun-if-changed=../../{file}");
    }
}

/// An .ico file with the drawing in every size, as PNG images.
fn ico(svg: &Path) -> Vec<u8> {
    let data = fs::read(svg).expect("read the SVG");
    let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).expect("parse the SVG");
    let images = SIZES.map(|size| png(&tree, size));

    let mut file = Vec::new();
    // Header: reserved, type 1 (icon), number of images.
    for value in [0, 1, SIZES.len() as u16] {
        file.extend(value.to_le_bytes());
    }
    let mut offset = 6 + 16 * SIZES.len();
    for (size, image) in SIZES.iter().zip(&images) {
        // 256 is written as 0.
        let side = *size as u8;
        // Width, height, palette size, reserved; then colour planes and bits per pixel.
        file.extend([side, side, 0, 0, 1, 0, 32, 0]);
        file.extend((image.len() as u32).to_le_bytes());
        file.extend((offset as u32).to_le_bytes());
        offset += image.len();
    }
    file.extend(images.iter().flatten());
    file
}

fn png(tree: &usvg::Tree, size: u32) -> Vec<u8> {
    let mut image = tiny_skia::Pixmap::new(size, size).expect("the size is not 0");
    let scale = size as f32 / tree.size().width();
    let transform = tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(tree, transform, &mut image.as_mut());
    image.encode_png().expect("encode the PNG")
}
