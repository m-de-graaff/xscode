//! Puts the app's icons in app.exe, drawn from the SVG files in `icons`.

use std::path::{Path, PathBuf};
use std::{env, fs};

use resvg::{tiny_skia, usvg};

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
