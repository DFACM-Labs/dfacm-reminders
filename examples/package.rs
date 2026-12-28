//! Copy the locally built Windows binary and embed the project's original DFACM artwork.
//! This is a build-time utility. The desktop application has no packaging dependency.
use desktop_core::product::Product;
use image::{ImageFormat, imageops::FilterType};
use std::{
    fs,
    io::{Cursor, Error, Result},
    os::windows::ffi::OsStrExt,
    path::Path,
};
use windows_sys::Win32::{
    Foundation::HANDLE,
    System::LibraryLoader::{BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW},
    UI::WindowsAndMessaging::{RT_GROUP_ICON, RT_ICON, RT_MANIFEST, RT_VERSION},
};

fn resource(h: HANDLE, kind: *const u16, id: u16, bytes: &[u8]) -> Result<()> {
    if unsafe {
        UpdateResourceW(
            h,
            kind,
            id as *const u16,
            0,
            bytes.as_ptr().cast(),
            bytes.len() as u32,
        )
    } == 0
    {
        Err(Error::last_os_error())
    } else {
        Ok(())
    }
}
fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}
fn align(v: &mut Vec<u8>) {
    while !v.len().is_multiple_of(4) {
        v.push(0);
    }
}
fn block(name: &str, text: bool, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0, 0];
    let length = if text { value.len() / 2 } else { value.len() };
    b.extend((length as u16).to_le_bytes());
    b.extend((text as u16).to_le_bytes());
    b.extend(utf16(name));
    align(&mut b);
    b.extend(value);
    for child in children {
        align(&mut b);
        b.extend(child);
    }
    let n = b.len() as u16;
    b[..2].copy_from_slice(&n.to_le_bytes());
    b
}
fn version(product: Product) -> Vec<u8> {
    let version = env!("CARGO_PKG_VERSION");
    let numbers = version
        .split('.')
        .map(|s| s.parse::<u32>().unwrap())
        .collect::<Vec<_>>();
    let ms = (numbers[0] << 16) | numbers[1];
    let ls = numbers[2] << 16;
    let fixed = [
        0xFEEF04BDu32,
        0x10000,
        ms,
        ls,
        ms,
        ls,
        0x3f,
        0,
        0x40004,
        1,
        0,
        0,
        0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect::<Vec<_>>();
    let fields = [
        ("CompanyName", "DFACM Labs"),
        ("FileDescription", product.title()),
        ("FileVersion", version),
        ("InternalName", product.identity()),
        ("OriginalFilename", product.filename()),
        ("ProductName", product.title()),
        ("ProductVersion", version),
    ]
    .into_iter()
    .map(|(key, s)| block(key, true, &utf16(s), &[]))
    .collect::<Vec<_>>();
    let table = block(
        "StringFileInfo",
        true,
        &[],
        &[block("080404B0", true, &[], &fields)],
    );
    let var = block(
        "VarFileInfo",
        true,
        &[],
        &[block("Translation", false, &[4, 8, 0xb0, 4], &[])],
    );
    block("VS_VERSION_INFO", false, &fixed, &[table, var])
}
fn populate(h: HANDLE, product: Product) -> Result<()> {
    let artwork = product.icon();
    let sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256];
    let mut dir = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    for (n, size) in sizes.into_iter().enumerate() {
        let mut png = Cursor::new(Vec::new());
        artwork
            .resize_exact(size, size, FilterType::Lanczos3)
            .write_to(&mut png, ImageFormat::Png)
            .expect("encode PNG");
        let bytes = png.into_inner();
        let id = n as u16 + 1;
        resource(h, RT_ICON, id, &bytes)?;
        dir.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        dir.extend((bytes.len() as u32).to_le_bytes());
        dir.extend(id.to_le_bytes());
    }
    resource(h, RT_GROUP_ICON, 1, &dir)?;
    resource(h, RT_VERSION, 1, &version(product))?;
    let manifest = include_str!("app.manifest")
        .replace("DFACM.Reminders", product.identity())
        .replace("DFACM Reminders", product.title())
        .replace("0.2.1.0", &format!("{}.0", env!("CARGO_PKG_VERSION")));
    resource(h, RT_MANIFEST, 1, manifest.as_bytes())
}
fn main() -> Result<()> {
    let root = Path::new("target/release");
    // On GNU, webview2-com-sys links the Microsoft loader dynamically. Use the
    // exact loader staged by Cargo for this build, never a DLL from the system PATH.
    #[cfg(target_env = "gnu")]
    {
        let mut loaders = Vec::new();
        let build = root.join("build");
        let nested = build.join("webview2-com-sys");
        for dir in fs::read_dir(if nested.is_dir() { &nested } else { &build })? {
            let dir = dir?;
            if nested.is_dir()
                || dir
                    .file_name()
                    .to_string_lossy()
                    .starts_with("webview2-com-sys-")
            {
                let path = dir.path().join("out/x64/WebView2Loader.dll");
                if path.is_file() {
                    loaders.push(fs::read(path)?);
                }
            }
        }
        loaders.sort();
        loaders.dedup();
        let [loader] = loaders.as_slice() else {
            return Err(Error::other(
                "Expected one WebView2 loader version. Clean and rebuild the release target.",
            ));
        };
        fs::write(root.join("WebView2Loader.dll"), loader)?;
    }
    let products = match std::env::args().nth(1).as_deref() {
        None => vec![Product::Dfacm, Product::Reader, Product::Codex],
        Some("dfacm") => vec![Product::Dfacm],
        Some("reader") => vec![Product::Reader],
        Some("codex") => vec![Product::Codex],
        _ => return Err(Error::other("Use: package [dfacm|reader|codex]")),
    };
    for product in products {
        let dest = root.join(product.filename());
        fs::copy(root.join(product.binary()), &dest)?;
        let file = dest
            .as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>();
        let h = unsafe { BeginUpdateResourceW(file.as_ptr(), 0) };
        if h.is_null() {
            return Err(Error::last_os_error());
        }
        let r = populate(h, product);
        let ok = unsafe { EndUpdateResourceW(h, r.is_err().into()) };
        r?;
        if ok == 0 {
            return Err(Error::last_os_error());
        }
        println!("{}", dest.display());
    }
    Ok(())
}
