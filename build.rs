//! Embeds the manifest and the program icon.

#[path = "src/icon.rs"]
mod icon;

/// An .ico file with uncompressed 32-bit images.
fn ico(sizes: &[usize]) -> Vec<u8> {
    let mut head = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut body = Vec::new();
    for &n in sizes {
        let mask = n.div_ceil(32) * 4 * n;
        let len = 40 + n * n * 4 + mask;
        let offset = 6 + 16 * sizes.len() + body.len();
        let side = if n == 256 { 0 } else { n as u8 };
        head.extend([side, side, 0, 0, 1, 0, 32, 0]);
        head.extend((len as u32).to_le_bytes());
        head.extend((offset as u32).to_le_bytes());
        for v in [40, n as u32, 2 * n as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
            body.extend(v.to_le_bytes());
        }
        let px = icon::rgba(n);
        for row in px.chunks(n * 4).rev() {
            for p in row.chunks(4) {
                body.extend([p[2], p[1], p[0], p[3]]);
            }
        }
        body.resize(body.len() + mask, 0);
    }
    head.extend(body);
    head
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/icon.rs");
    println!("cargo:rerun-if-changed=app.manifest");
    // Layered child windows need the Windows 8+ supportedOS entry.
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{dir}\\app.manifest");

    let path = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("app.ico");
    std::fs::write(&path, ico(&[16, 20, 24, 32, 48, 64, 256])).unwrap();
    let mut res = winresource::WindowsResource::new();
    res.set_icon(path.to_str().unwrap());
    res.set("ProductName", "Wallpaper RS");
    res.set("FileDescription", "Wallpaper RS");
    res.compile().unwrap();
}
